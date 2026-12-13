use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::Duration;

const MAGIC_COOKIE: u32 = 0x2112_A442;
const BINDING_REQUEST: u16 = 0x0001;
const BINDING_RESPONSE: u16 = 0x0101;
const ATTR_MAPPED_ADDRESS: u16 = 0x0001;
const ATTR_XOR_MAPPED_ADDRESS: u16 = 0x0020;

pub fn discover_server_reflexive(socket: &UdpSocket, server: &str) -> Option<SocketAddr> {
    let server = server
        .to_socket_addrs()
        .ok()?
        .find(|addr| addr.is_ipv4())
        .or_else(|| server.to_socket_addrs().ok()?.next())?;

    let transaction = transaction_id();
    let request = binding_request(transaction);

    let previous = socket.read_timeout().ok().flatten();
    socket
        .set_read_timeout(Some(Duration::from_millis(1500)))
        .ok()?;
    let result = send_and_receive(socket, server, &request, transaction);
    let _ = socket.set_read_timeout(previous);
    result
}

fn send_and_receive(
    socket: &UdpSocket,
    server: SocketAddr,
    request: &[u8],
    transaction: [u8; 12],
) -> Option<SocketAddr> {

    for _ in 0..3 {
        socket.send_to(request, server).ok()?;
        let deadline = std::time::Instant::now() + Duration::from_millis(1500);
        let mut buffer = [0u8; 1024];
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                break;
            }
            let _ = socket.set_read_timeout(Some(remaining.min(Duration::from_millis(500))));
            match socket.recv_from(&mut buffer) {
                Ok((len, _)) => {
                    if let Some(addr) = parse_binding_response(&buffer[..len], transaction) {
                        return Some(addr);
                    }

                }
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                    ) =>
                {

                }
                Err(_) => break,
            }
        }
    }
    None
}

fn transaction_id() -> [u8; 12] {
    let mut id = [0u8; 12];
    if getrandom::getrandom(&mut id).is_err() {

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let nanos = now.as_nanos().to_le_bytes();
        for (slot, byte) in id.iter_mut().zip(nanos.iter().cycle()) {
            *slot = *byte;
        }
    }
    id
}

fn binding_request(transaction: [u8; 12]) -> Vec<u8> {
    let mut out = Vec::with_capacity(20);
    out.extend_from_slice(&BINDING_REQUEST.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&MAGIC_COOKIE.to_be_bytes());
    out.extend_from_slice(&transaction);
    out
}

fn parse_binding_response(data: &[u8], transaction: [u8; 12]) -> Option<SocketAddr> {
    if data.len() < 20 {
        return None;
    }
    let kind = u16::from_be_bytes([data[0], data[1]]);
    let length = u16::from_be_bytes([data[2], data[3]]) as usize;
    let cookie = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
    if kind != BINDING_RESPONSE || cookie != MAGIC_COOKIE {
        return None;
    }
    if data[8..20] != transaction {
        return None;
    }
    if data.len() < 20 + length {
        return None;
    }

    let mut offset = 20;
    let end = 20 + length;
    let mut fallback = None;
    while offset + 4 <= end {
        let attr = u16::from_be_bytes([data[offset], data[offset + 1]]);
        let attr_len = u16::from_be_bytes([data[offset + 2], data[offset + 3]]) as usize;
        offset += 4;
        if offset + attr_len > end {
            return None;
        }
        let value = &data[offset..offset + attr_len];
        match attr {
            ATTR_XOR_MAPPED_ADDRESS => {
                if let Some(addr) = parse_mapped_address(value, true, transaction) {
                    return Some(addr);
                }
            }
            ATTR_MAPPED_ADDRESS => {
                if fallback.is_none() {
                    fallback = parse_mapped_address(value, false, transaction);
                }
            }
            _ => {}
        }

        offset += (attr_len + 3) & !3;
    }
    fallback
}

fn parse_mapped_address(value: &[u8], xor: bool, transaction: [u8; 12]) -> Option<SocketAddr> {
    if value.len() < 4 {
        return None;
    }
    let family = value[1];
    let mut port = u16::from_be_bytes([value[2], value[3]]);
    if xor {
        port ^= (MAGIC_COOKIE >> 16) as u16;
    }
    match family {
        0x01 => {
            if value.len() < 8 {
                return None;
            }
            let mut octets = [value[4], value[5], value[6], value[7]];
            if xor {
                let mask = MAGIC_COOKIE.to_be_bytes();
                for (byte, mask) in octets.iter_mut().zip(mask) {
                    *byte ^= mask;
                }
            }
            Some(SocketAddr::new(
                IpAddr::V4(Ipv4Addr::from(octets)),
                port,
            ))
        }
        0x02 => {
            if value.len() < 20 {
                return None;
            }
            let mut octets = [0u8; 16];
            octets.copy_from_slice(&value[4..20]);
            if xor {

                let mut mask = [0u8; 16];
                mask[..4].copy_from_slice(&MAGIC_COOKIE.to_be_bytes());
                mask[4..].copy_from_slice(&transaction);
                for (byte, mask) in octets.iter_mut().zip(mask) {
                    *byte ^= mask;
                }
            }
            Some(SocketAddr::new(IpAddr::V6(Ipv6Addr::from(octets)), port))
        }
        _ => None,
    }
}

