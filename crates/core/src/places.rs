use std::ops::Deref;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    list: Vec<isize>,
    room: usize,
}

impl Places {
    pub fn of(list: Vec<isize>) -> Places {
        let room = list.len();
        Places { list, room }
    }
    pub fn room(&self) -> usize {
        self.room
    }
    pub fn settle(&mut self) -> bool {
        std::mem::replace(&mut self.room, self.list.len()) != self.list.len()
    }
    pub fn sync(&mut self, now: &[isize]) -> bool {
        let mut list: Vec<isize> = self.list.iter().filter(|h| now.contains(h)).copied().collect();
        list.extend(now.iter().filter(|h| !self.list.contains(h)));
        let changed = list != self.list;
        self.room = self.room.max(list.len());
        self.list = list;
        changed
    }
    pub fn choice(&self, was: Option<isize>, place: usize) -> usize {
        let still = was.and_then(|w| self.list.iter().position(|h| *h == w));
        still.unwrap_or(place.min(self.list.len().saturating_sub(1)))
    }
}
impl Deref for Places {
    type Target = [isize];
    fn deref(&self) -> &[isize] {
        &self.list
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_layout_stays_while_windows_are_closed() {
        let mut p = Places::of(vec![1, 2, 3, 4, 5]);
        assert!(p.sync(&[5, 1, 3, 4]));
        assert_eq!((&*p, p.room(), p.choice(Some(2), 1), p.choice(Some(4), 3)), (&[1, 3, 4, 5][..], 5, 1, 2));
        assert!(p.sync(&[1, 3, 4]));
        assert_eq!((p.room(), p.choice(Some(5), 3)), (5, 2));
        assert!(!p.sync(&[4, 3, 1]));
        assert!(p.sync(&[1, 3, 4, 6]));
        assert_eq!((&*p, p.room()), (&[1, 3, 4, 6][..], 5));
        assert!(p.settle() && !p.settle());
        assert!(p.sync(&[1, 3, 4, 6, 7]));
        assert_eq!(p.room(), 5);
        p.sync(&[]);
        assert_eq!((p.len(), p.room(), p.choice(Some(1), 0)), (0, 5, 0));
    }
}
