//! Places: how many of one kind of work are under way, and who has them.
//!
//! One who asks for much shall not leave the others with nothing. So the
//! places go in three steps, by how many are taken ([`Rule`]): the first to
//! anybody, the next to whoever has less than a share, the last to whoever has
//! none. A place is a value: dropped, it is free again, also when its task
//! panics. Only who has a place or waits for one is remembered, so nothing
//! grows past the places and the line.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::oneshot;

use crate::Person;

/// Whom a place is counted against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Who {
    /// A network address, see [`Who::at`].
    Address {
        /// The address, or the net it stands for.
        net: IpAddr,
        /// The net above it, whose share is twice as large.
        above: Option<IpAddr>,
    },
    /// A person who is signed in, see [`Who::person`].
    Person(String),
    /// A visitor whose address nobody named. They have no share, and the last
    /// places are not for them.
    Unnamed,
}

/// Before the IPv4 address of a visitor whom a translator brings to a host that
/// has IPv6 alone (RFC 6052).
const TRANSLATED: [u16; 6] = [0x64, 0xff9b, 0, 0, 0, 0];

/// The net whose devices have one address each: a tailnet's.
const TAILNET: [u16; 3] = [0xfd7a, 0x115c, 0xa1e0];

impl Who {
    /// A visitor at `address`. An IPv4 one counts by itself, also when it is
    /// written as IPv6 or a translator stands before it. An IPv6 one counts as its /64, since one machine there
    /// takes any address it likes, and with it the /48 above. A tailnet's
    /// device has one address and counts by it alone.
    pub fn at(address: IpAddr) -> Who {
        let mut address = address.to_canonical();
        if let IpAddr::V6(v6) = address
            && v6.segments()[..6] == TRANSLATED
        {
            let [.., a, b, c, d] = v6.octets();
            address = IpAddr::from([a, b, c, d]);
        }
        let (net, above) = match address {
            IpAddr::V6(v6) if v6.segments()[..3] != TAILNET => {
                let first = |n: usize| {
                    let mut s = v6.segments();
                    s[n..].fill(0);
                    IpAddr::V6(Ipv6Addr::from(s))
                };
                (first(4), Some(first(3)))
            }
            whole => (whole, None),
        };
        Who::Address { net, above }
    }

    /// `person`, with one share for all the sign-ins of their account
    /// ([`Person::counted_as`]).
    pub fn person(person: &Person) -> Who {
        Who::Person(person.counted_as())
    }

    /// The counts it is in, each with how many shares that count may have.
    fn counts(&self) -> Vec<(Count, usize)> {
        match self {
            Who::Address { net, above } => {
                let above = above.map(|a| (Count::Above(a), 2));
                [Some((Count::Net(*net), 1)), above]
                    .into_iter()
                    .flatten()
                    .collect()
            }
            Who::Person(one) => vec![(Count::Person(one.clone()), 1)],
            Who::Unnamed => Vec::new(),
        }
    }
}

impl Who {
    /// The widest count it is in: where one can have many of the narrower.
    fn widest(&self) -> Option<Count> {
        self.counts().pop().map(|(count, _)| count)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Count {
    Net(IpAddr),
    Above(IpAddr),
    Person(String),
}

/// How many places there are and who may have them.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// All of them.
    pub all: usize,
    /// While fewer are taken, anybody may have one more.
    pub anybody: usize,
    /// From this many on, only who has none may have one.
    pub newcomers: usize,
    /// How many those of whom nothing is known may have, all together.
    pub unnamed: usize,
    /// How many one may have in between.
    pub share: usize,
    /// How many may wait for a place at once.
    pub line: usize,
    /// How many of them may be one's own.
    pub line_share: usize,
    /// How long each waits.
    pub wait: Duration,
    /// Whether who waits is counted among all the places, see [`Rule::within`].
    pub within: bool,
}

/// How large the program is that a rule is for: the connections it serves at once,
/// of those that the rules are written for.
#[derive(Clone, Copy, Debug)]
pub struct Size {
    served: usize,
    whole: usize,
}

impl Size {
    /// As large as the rules are written for.
    pub const WHOLE: Size = Size::of(1, 1);

    /// `served` connections, by rules that are written for `whole`.
    pub const fn of(served: usize, whole: usize) -> Size {
        Size { served, whole }
    }

    /// Of `n` that the program as written has, how many this one has.
    pub const fn part(self, n: usize) -> usize {
        n * self.served / self.whole
    }
}

/// The requests that one page of a browser may have under way together. A smaller
/// program gives one no share below it, as long as it has the places.
const ONE_PAGE: usize = 4;

impl Rule {
    /// The rule for a program of `size`. Whoever has a place or waits for one holds a
    /// connection, so each number is as much smaller as the program is: what a table
    /// may take of the connections is the same part at every size.
    #[must_use]
    pub fn at(self, size: Size) -> Rule {
        self.cut_to(size.part(self.all))
    }

    /// The same for a table that is small beside the connections, or that bounds
    /// something else than them. As much smaller as the program, a few would have it
    /// whole. So it keeps an eighth of the connections, as long as it has that many.
    #[must_use]
    pub fn at_an_eighth(self, size: Size) -> Rule {
        self.cut_to(size.part(self.all).max(size.served / 8))
    }

    /// The same rule with `all` places and not more than it had, each other number as
    /// much smaller. A table has one place at the least, for whoever comes.
    #[must_use]
    pub fn cut_to(self, all: usize) -> Rule {
        let all = all.clamp(1, self.all);
        let size = Size::of(all, self.all);
        let line = size.part(self.line);
        let share = |n: usize, of: usize| size.part(n).max(n.min(ONE_PAGE)).min(of);
        Rule {
            all,
            anybody: size.part(self.anybody),
            newcomers: size.part(self.newcomers),
            unnamed: size.part(self.unnamed).max(1),
            share: share(self.share, all),
            line,
            line_share: share(self.line_share, line),
            ..self
        }
    }

    /// `all` places, half of them for anybody and the last quarter for who has
    /// none, with no line to wait in.
    pub const fn of(all: usize, share: usize) -> Rule {
        Rule {
            all,
            anybody: all / 2,
            newcomers: all / 4 * 3,
            unnamed: all / 4 * 3,
            share,
            line: 0,
            line_share: 0,
            wait: Duration::ZERO,
            within: false,
        }
    }

    /// The same places, none of them for more than a share.
    pub const fn by_share_alone(self) -> Rule {
        Rule { anybody: 0, ..self }
    }

    /// The same places, and one may have a whole share of the last ones too.
    pub const fn to_the_last(self) -> Rule {
        Rule {
            newcomers: self.all,
            ..self
        }
    }

    /// The same places with a line of `line`, of which `line_share` are one's.
    pub const fn with_line(self, line: usize, line_share: usize, wait: Duration) -> Rule {
        Rule {
            line,
            line_share,
            wait,
            ..self
        }
    }

    /// The same places, for work that costs as much while it waits as while it is
    /// done. Those who wait and those who have a place are no more than all the
    /// places together. Only who has a whole share waits, for one of their own to
    /// come free. Nobody goes without a place for those who wait: where all are
    /// spoken for, the last who came of whoever has most in the line leaves it, for
    /// whoever may have a place, and for whoever has fewer in the line.
    pub const fn within(self) -> Rule {
        Rule {
            within: true,
            ..self
        }
    }
}

/// Why somebody has no place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Full {
    /// They have as many as one may: another could still have one.
    Share,
    /// There is none for them, whatever they have.
    All,
}

/// The places of one [`Rule`].
#[derive(Clone)]
pub struct Places(Arc<Inner>);

struct Inner {
    rule: Rule,
    table: Mutex<Table>,
}

#[derive(Default)]
struct Table {
    taken: usize,
    held: HashMap<Count, usize>,
    line: VecDeque<Waiting>,
    /// The number of the next one in the line.
    next: u64,
}

struct Waiting {
    number: u64,
    who: Who,
    go: oneshot::Sender<Place>,
}

impl fmt::Debug for Places {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let table = self.0.lock();
        f.debug_struct("Places")
            .field("taken", &table.taken)
            .field("waiting", &table.line.len())
            .finish_non_exhaustive()
    }
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, Table> {
        self.table.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Table {
    /// Whether `who` may have one more, by `rule`.
    fn may(&self, rule: &Rule, who: &Who) -> Result<(), Full> {
        if self.taken >= rule.all {
            return Err(Full::All);
        }
        if self.taken < rule.anybody {
            return Ok(());
        }
        let counts = who.counts();
        if counts.is_empty() {
            let open = self.taken < rule.unnamed;
            return if open { Ok(()) } else { Err(Full::All) };
        }
        let has = |count: &Count| self.held.get(count).copied().unwrap_or(0);
        let late = self.taken >= rule.newcomers;
        let over = counts.iter().any(|(count, shares)| {
            // The net above is of many: it keeps its share to the end.
            let most = if late && *shares == 1 {
                1
            } else {
                rule.share * shares
            };
            has(count) >= most
        });
        if over { Err(Full::Share) } else { Ok(()) }
    }

    fn count_in(&mut self, who: &Who) {
        self.taken += 1;
        for (count, _) in who.counts() {
            *self.held.entry(count).or_default() += 1;
        }
    }

    fn count_out(&mut self, who: &Who) {
        self.taken -= 1;
        for (count, _) in who.counts() {
            if let Some(n) = self.held.get_mut(&count) {
                *n -= 1;
                if *n == 0 {
                    self.held.remove(&count);
                }
            }
        }
    }

    /// Whether there is one more to be had, waited for or taken.
    fn has_room(&self, rule: &Rule) -> bool {
        !rule.within || self.taken + self.line.len() < rule.all
    }

    /// Who has most in the line, and how many.
    fn longest(&self) -> Option<(Count, usize)> {
        let mut lines = HashMap::<Count, usize>::new();
        for w in &self.line {
            if let Some(count) = w.who.widest() {
                *lines.entry(count).or_default() += 1;
            }
        }
        lines.into_iter().max_by_key(|(_, n)| *n)
    }

    /// The last who came of `count` leaves the line, and is told so by that.
    fn turn_away(&mut self, count: &Count) {
        let last = |w: &Waiting| w.who.widest().as_ref() == Some(count);
        if let Some(at) = self.line.iter().rposition(last) {
            self.line.remove(at);
        }
    }

    /// Room for one more place, which is `who`'s by the rule.
    fn make_room(&mut self, rule: &Rule) {
        if !self.has_room(rule)
            && let Some((count, _)) = self.longest()
        {
            self.turn_away(&count);
        }
    }

    /// Room for `who` in a line that is full: from whoever has more in it, also
    /// once `who` has one more.
    fn make_line(&mut self, who: &Who) -> Result<(), Full> {
        let own = who.widest();
        let has = |w: &&Waiting| w.who.widest() == own;
        let has = self.line.iter().filter(has).count();
        match self.longest() {
            Some((count, most)) if most > has + 1 => {
                self.turn_away(&count);
                Ok(())
            }
            _ => Err(Full::All),
        }
    }

    /// Whether `who` may stand in the line.
    fn may_wait(&mut self, rule: &Rule, who: &Who) -> Result<(), Full> {
        let full = self.line.len() >= rule.line || !self.has_room(rule);
        if full && !rule.within {
            return Err(Full::All);
        }
        let counts = who.counts();
        // As with the places, a quarter is left to those with a name.
        if counts.is_empty() && self.line.len() >= rule.line / 4 * 3 {
            return Err(Full::All);
        }
        let over = counts.iter().any(|(count, shares)| {
            let same = |w: &&Waiting| w.who.counts().iter().any(|(c, _)| c == count);
            self.line.iter().filter(same).count() >= rule.line_share * shares
        });
        if over {
            return Err(Full::Share);
        }
        if full { self.make_line(who) } else { Ok(()) }
    }

    /// Takes the first in the line who may have a place out of it, and counts
    /// them in.
    fn next_in_line(&mut self, rule: &Rule) -> Option<Waiting> {
        let at = self
            .line
            .iter()
            .position(|w| self.may(rule, &w.who).is_ok())?;
        let first = self.line.remove(at)?;
        self.count_in(&first.who);
        Some(first)
    }
}

impl Places {
    pub fn new(rule: Rule) -> Places {
        Places(Arc::new(Inner {
            rule,
            table: Mutex::default(),
        }))
    }

    /// A place for `who` now, or why there is none.
    pub fn take(&self, who: &Who) -> Result<Place, Full> {
        let mut table = self.0.lock();
        table.may(&self.0.rule, who)?;
        table.make_room(&self.0.rule);
        table.count_in(who);
        drop(table);
        Ok(self.place(who.clone()))
    }

    /// A place for `who`, now or as soon as one comes free in the time of the
    /// rule. One that comes free goes to the first in the line who may have it.
    pub async fn wait(&self, who: &Who) -> Result<Place, Full> {
        let (go, mut come) = oneshot::channel();
        let number = {
            let mut table = self.0.lock();
            let Err(full) = table.may(&self.0.rule, who) else {
                table.make_room(&self.0.rule);
                table.count_in(who);
                drop(table);
                return Ok(self.place(who.clone()));
            };
            let waits = !self.0.rule.within || full == Full::Share;
            if self.0.rule.line == 0 || !waits {
                return Err(full);
            }
            table.may_wait(&self.0.rule, who)?;
            let number = table.next;
            table.next += 1;
            table.line.push_back(Waiting {
                number,
                who: who.clone(),
                go,
            });
            number
        };
        // Whoever stops waiting, by time or by going, leaves the line.
        let _left = Leaves {
            places: self,
            number,
        };
        if let Ok(Ok(place)) = tokio::time::timeout(self.0.rule.wait, &mut come).await {
            return Ok(place);
        }
        let why = self.0.lock().may(&self.0.rule, who);
        Err(why.err().unwrap_or(Full::All))
    }

    /// How many wait for one.
    pub fn waiting(&self) -> usize {
        self.0.lock().line.len()
    }

    /// How many are taken.
    pub fn taken(&self) -> usize {
        self.0.lock().taken
    }

    fn place(&self, who: Who) -> Place {
        Place {
            who,
            of: self.clone(),
        }
    }
}

struct Leaves<'a> {
    places: &'a Places,
    number: u64,
}

impl Drop for Leaves<'_> {
    fn drop(&mut self) {
        let mut table = self.places.0.lock();
        table.line.retain(|w| w.number != self.number);
    }
}

/// A place that is taken. Dropped, it is free again.
#[must_use = "a place dropped is free again"]
pub struct Place {
    who: Who,
    of: Places,
}

impl fmt::Debug for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Not whose it is: that is for the counting, and for no log.
        f.debug_struct("Place").finish_non_exhaustive()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.of.0.lock().count_out(&self.who);
        loop {
            let next = self.of.0.lock().next_in_line(&self.of.0.rule);
            let Some(Waiting { who, go, .. }) = next else {
                return;
            };
            // Who left just now drops the place here, which frees it again.
            let _ = go.send(self.of.place(who));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Secret;

    /// The rule of the trades of a sign-in.
    const TRADES: Rule = Rule::of(64, 8);

    fn at(address: &str) -> Who {
        Who::at(address.parse().expect("an address"))
    }

    fn v4(n: usize) -> Who {
        at(&format!("192.0.2.{n}"))
    }

    /// Takes places for `who` until there is none, and says how many and why.
    fn all(places: &Places, who: &Who, into: &mut Vec<Place>) -> (usize, Full) {
        for n in 0.. {
            match places.take(who) {
                Ok(place) => into.push(place),
                Err(why) => return (n, why),
            }
        }
        unreachable!()
    }

    #[test]
    fn one_address_has_half_and_another_gets_in() {
        let places = Places::new(TRADES);
        let mut held = Vec::new();
        assert_eq!(all(&places, &v4(1), &mut held), (32, Full::Share));
        assert_eq!(all(&places, &v4(2), &mut held), (8, Full::Share));
        assert_eq!(all(&places, &v4(3), &mut held), (8, Full::Share));
        // The last quarter goes to who has none, one each.
        for n in 4..20 {
            assert_eq!(all(&places, &v4(n), &mut held).0, 1, "{n}");
        }
        assert_eq!(all(&places, &v4(20), &mut held), (0, Full::All));
        assert_eq!(places.taken(), 64);
        // One that ends is free for the next who may have it.
        held.pop();
        assert_eq!(places.take(&v4(1)).err(), Some(Full::Share));
        assert!(places.take(&v4(20)).is_ok());
        drop(held);
        assert_eq!(places.taken(), 0);
        assert!(places.0.lock().held.is_empty(), "nobody is remembered");
    }

    #[test]
    fn a_net_of_many_addresses_has_half() {
        let places = Places::new(TRADES);
        let mut held = Vec::new();
        for n in 0..300 {
            held.extend(places.take(&at(&format!("2001:db8:1:{n:x}::1"))));
        }
        assert_eq!(held.len(), 32);
        assert!(places.take(&at("2001:db8:2::1")).is_ok());
        // When they have ended the wider net has its two shares again, beside others.
        held.clear();
        assert_eq!(all(&places, &v4(1), &mut held), (32, Full::Share));
        for n in 0..300 {
            held.extend(places.take(&at(&format!("2001:db8:1:{n:x}::1"))));
        }
        assert_eq!(held.len(), 32 + 16);
        drop(held);
        assert!(places.0.lock().held.is_empty(), "nobody is remembered");
    }

    /// Each number is as much smaller as the program, a share has the requests of one
    /// page as long as the table has them, and no table is without a place.
    #[test]
    fn a_rule_for_a_smaller_program_has_each_number_smaller() {
        let rule = Rule::of(64, 8).with_line(256, 64, Duration::from_secs(2));
        let numbers = |served| {
            let r = rule.at(Size::of(served, 1536));
            let line = [r.line, r.line_share];
            ([r.all, r.anybody, r.newcomers, r.unnamed, r.share], line)
        };
        assert_eq!(numbers(1536), ([64, 32, 48, 48, 8], [256, 64]));
        assert_eq!(numbers(768), ([32, 16, 24, 24, 4], [128, 32]));
        assert_eq!(numbers(303), ([12, 6, 9, 9, 4], [48, 12]));
        assert_eq!(numbers(16), ([1, 0, 0, 1, 1], [4, 4]));
        // An eighth of the connections, and never more than there were.
        let eighth = |served| rule.at_an_eighth(Size::of(served, 1536)).all;
        assert_eq!([16, 303, 512, 1536].map(eighth), [2, 37, 64, 64]);
        assert_eq!(rule.at_an_eighth(Size::WHOLE).all, 64);
        // Those of no known address have the one place there is.
        let one = Places::new(rule.at(Size::of(16, 1536)));
        assert!(one.take(&Who::Unnamed).is_ok());
    }

    #[test]
    fn who_has_no_address_leaves_the_last_quarter() {
        let places = Places::new(TRADES);
        let mut held = Vec::new();
        assert_eq!(all(&places, &Who::Unnamed, &mut held), (48, Full::All));
        assert!(places.take(&v4(1)).is_ok());
    }

    #[test]
    fn an_address_counts_as_what_one_machine_has() {
        assert_eq!(at("2001:db8:1:2:3::4"), at("2001:db8:1:2::9"));
        assert_ne!(at("2001:db8:1:2::1"), at("2001:db8:1:3::1"));
        assert_eq!(at("::ffff:192.0.2.1"), at("192.0.2.1"));
        assert_eq!(at("64:ff9b::192.0.2.1"), at("192.0.2.1"));
        // Each device of a tailnet by itself, and none for its net.
        let [a, b, c] = TAILNET;
        let device = |n| Who::at(Ipv6Addr::new(a, b, c, 0, 0, 0, 0, n).into());
        assert_ne!(device(1), device(2));
        let device = device(1);
        assert!(matches!(device, Who::Address { above: None, .. }));
    }

    #[test]
    fn a_share_alone_holds_from_the_first_place() {
        let places = Places::new(Rule::of(128, 8).by_share_alone());
        let mut held = Vec::new();
        let person = |n: usize| {
            let handle = Secret::new("made-up");
            Who::person(&Person::new(format!("person-{n}"), handle, None))
        };
        for n in 0..12 {
            assert_eq!(all(&places, &person(n), &mut held), (8, Full::Share));
        }
        assert_eq!(all(&places, &person(12), &mut held), (1, Full::Share));
    }

    #[tokio::test]
    async fn a_place_comes_back_when_its_task_dies() {
        let places = Places::new(TRADES);
        let place = places.take(&v4(1)).expect("a place");
        let died = tokio::spawn(async move {
            let _place = place;
            panic!("the task of the test dies");
        });
        assert!(died.await.is_err());
        assert_eq!(places.taken(), 0);
    }

    const LINED: Rule = Rule::of(4, 2).with_line(3, 2, Duration::from_secs(2));

    /// Those of whom nothing is known leave a quarter of the line to the others.
    #[tokio::test(start_paused = true)]
    async fn the_unnamed_have_no_whole_line() {
        let places = Places::new(Rule::of(4, 2).with_line(8, 8, Duration::from_secs(2)));
        let mut held = Vec::new();
        all(&places, &Who::Unnamed, &mut held);
        for _ in 0..6 {
            let places = places.clone();
            tokio::spawn(async move { places.wait(&Who::Unnamed).await });
            tokio::task::yield_now().await;
        }
        assert_eq!(places.0.lock().line.len(), 6);
        let began = tokio::time::Instant::now();
        assert_eq!(places.wait(&Who::Unnamed).await.err(), Some(Full::All));
        assert_eq!(began.elapsed(), Duration::ZERO, "it waited");
        all(&places, &v4(1), &mut held);
        let one = v4(1);
        let waits = places.wait(&one);
        assert!(
            tokio::time::timeout(Duration::from_secs(1), waits)
                .await
                .is_err()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_free_place_goes_to_the_first_in_line_who_may_have_it() {
        let places = Places::new(LINED);
        let mut held = Vec::new();
        assert_eq!(all(&places, &v4(1), &mut held), (2, Full::Share));
        assert_eq!(all(&places, &v4(2), &mut held), (1, Full::Share));
        assert_eq!(all(&places, &v4(3), &mut held), (1, Full::All));
        let line = |who: Who| {
            let places = places.clone();
            tokio::spawn(async move { places.wait(&who).await })
        };
        // The one with two waits first, but may not have the last place.
        let first = line(v4(1));
        tokio::task::yield_now().await;
        let second = line(v4(4));
        tokio::task::yield_now().await;
        let third = line(v4(5));
        tokio::task::yield_now().await;
        // The line is full.
        assert_eq!(places.wait(&v4(6)).await.err(), Some(Full::All));
        held.pop();
        let got = second.await.expect("no panic").expect("a place");
        assert_eq!(got.who, v4(4));
        assert_eq!(first.await.expect("no panic").err(), Some(Full::All));
        assert_eq!(third.await.expect("no panic").err(), Some(Full::All));
        assert!(places.0.lock().line.is_empty(), "nobody waits any more");
    }

    #[tokio::test(start_paused = true)]
    async fn who_waits_too_long_is_told_why_and_when() {
        let places = Places::new(LINED);
        let mut held = Vec::new();
        assert_eq!(all(&places, &v4(1), &mut held), (2, Full::Share));
        let began = tokio::time::Instant::now();
        let who = v4(1);
        let (one, two, three) = tokio::join!(places.wait(&who), places.wait(&who), async {
            let more = places.wait(&v4(1)).await;
            assert_eq!(began.elapsed(), Duration::ZERO, "their part is full");
            more
        });
        for none in [one, two, three] {
            assert_eq!(none.err(), Some(Full::Share));
        }
        assert_eq!(began.elapsed(), Duration::from_secs(2));
    }

    /// Where those who have a place and those who wait are all there is room for, who
    /// may have a place gets it, whether they would wait or not. The last who came of
    /// the longest line makes room, and all together stay as many as they were.
    #[tokio::test(start_paused = true)]
    async fn a_place_comes_from_the_longest_line_where_all_are_spoken_for() {
        let rule = Rule::of(12, 4).by_share_alone().to_the_last();
        for would_wait in [false, true] {
            let places = Places::new(rule.with_line(8, 8, Duration::from_secs(2)).within());
            let mut held = Vec::new();
            let mut lines = Vec::new();
            for (n, many) in [(1, 3), (2, 1)] {
                assert_eq!(all(&places, &v4(n), &mut held), (4, Full::Share));
                for _ in 0..many {
                    let places = places.clone();
                    lines.push(tokio::spawn(async move { places.wait(&v4(n)).await }));
                    tokio::task::yield_now().await;
                }
            }
            assert_eq!((places.taken(), places.waiting()), (8, 4));
            for gone in [2, 1] {
                held.push(match would_wait {
                    true => places.wait(&v4(3)).await.expect("a place"),
                    false => places.take(&v4(3)).expect("a place"),
                });
                tokio::task::yield_now().await;
                assert_eq!(places.taken() + places.waiting(), 12, "{would_wait}");
                let left: Vec<_> = lines.iter().map(|w| w.is_finished()).collect();
                let stays = [false, gone <= 1, true, false];
                assert_eq!(left, stays, "{would_wait}");
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn who_leaves_the_line_leaves_nothing_behind() {
        let places = Places::new(LINED);
        let mut held = Vec::new();
        assert_eq!(all(&places, &v4(1), &mut held), (2, Full::Share));
        let one = v4(1);
        let gone = tokio::time::timeout(Duration::from_secs(1), places.wait(&one));
        assert!(gone.await.is_err());
        assert!(places.0.lock().line.is_empty());
        drop(held);
        assert_eq!(places.taken(), 0);
    }
}
