//! Stable persisted page identifiers and navigation configuration repair.
use crate::config::DesktopPrefs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub(super) enum PageId {
    Music = 0,
    Prayer = 1,
    Notifications = 2,
    Timer = 3,
    Agenda = 4,
    Notes = 5,
    Water = 6,
    Shelf = 7,
    Control = 8,
    Widgets = 9,
    Dock = 10,
}

impl PageId {
    pub(super) const ALL: [Self; 11] = [
        Self::Music,
        Self::Prayer,
        Self::Notifications,
        Self::Timer,
        Self::Agenda,
        Self::Notes,
        Self::Water,
        Self::Shelf,
        Self::Control,
        Self::Widgets,
        Self::Dock,
    ];
    pub(super) fn from_id(id: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|p| *p as i32 == id)
    }
}

pub(super) fn order(c: &DesktopPrefs) -> Vec<i32> {
    let mut ids = Vec::new();
    for id in c
        .page_order
        .iter()
        .copied()
        .chain(PageId::ALL.map(|p| p as i32))
    {
        if PageId::from_id(id).is_some() && !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

#[test]
fn extends_old_order_without_changing_ids() {
    let c = DesktopPrefs {
        page_order: vec![3, -1, 3, 6, 1],
        ..Default::default()
    };
    assert_eq!(order(&c), [3, 6, 1, 0, 2, 4, 5, 7, 8, 9, 10]);
    for id in 0..11 {
        assert_eq!(PageId::from_id(id).unwrap() as i32, id);
    }
}
