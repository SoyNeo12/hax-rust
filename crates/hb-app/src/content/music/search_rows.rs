use super::types::{SearchResults, SearchTab};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Song(usize),
    Artist(usize),
    Album(usize),
    List(usize),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub item: Item,
    pub best: bool,
}
pub fn build(out: &mut Vec<Row>, s: &SearchResults, tab: SearchTab, term: &str) {
    out.clear();
    let all = tab == SearchTab::All;
    if all {
        let q = term.trim().to_lowercase();
        let first = s
            .artists
            .iter()
            .position(|x| x.name.to_lowercase() == q)
            .map(Item::Artist)
            .or_else(|| {
                s.albums
                    .iter()
                    .position(|x| x.title.to_lowercase() == q)
                    .map(Item::Album)
            })
            .or_else(|| (!s.songs.is_empty()).then_some(Item::Song(0)))
            .or_else(|| (!s.artists.is_empty()).then_some(Item::Artist(0)))
            .or_else(|| (!s.albums.is_empty()).then_some(Item::Album(0)))
            .or_else(|| (!s.playlists.is_empty()).then_some(Item::List(0)));
        if let Some(item) = first {
            out.push(Row { item, best: true });
        }
    }
    let mut append = |len: usize, kind: fn(usize) -> Item| {
        out.extend((0..len).map(|i| Row {
            item: kind(i),
            best: false,
        }))
    };
    if all || tab == SearchTab::Songs {
        append(
            if all {
                s.songs.len().min(6)
            } else {
                s.songs.len()
            },
            Item::Song,
        );
    }
    if all || tab == SearchTab::Artists {
        append(s.artists.len(), Item::Artist);
    }
    if all || tab == SearchTab::Albums {
        append(s.albums.len(), Item::Album);
    }
    if all || tab == SearchTab::Playlists {
        append(s.playlists.len(), Item::List);
    }
}

