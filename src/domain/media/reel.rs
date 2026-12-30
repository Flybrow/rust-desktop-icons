pub const REST_MS: f64 = 30_000.;
pub const RETRY_MS: f64 = 10_000.;
pub const PAGE_MS: f64 = 120_000.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Refused,
    Unreachable,
    Unsupported,
    Gone,
}

pub fn fault(why: &str) -> Fault {
    match why {
        "login" => Fault::Refused,
        "gone" | "private" => Fault::Gone,
        "runtime" => Fault::Unsupported,
        _ => Fault::Unreachable,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Run {
    #[default]
    Closed,
    Opening,
    Playing,
    Paused,
    Failed(Fault),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Facts {
    pub run: Run,
    pub wanted: bool,
    pub visible: bool,
    pub seen: bool,
    pub audible: bool,
    pub poster: bool,
    pub page: bool,
    pub heals: bool,
    pub rest_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Stay,
    Open(bool),
    Play,
    Pause,
    Close,
}

pub fn next(f: &Facts) -> Step {
    let go = f.wanted && f.visible && (f.seen || f.audible && !f.page);
    let (rest, retry) = if f.page { (PAGE_MS, PAGE_MS) } else { (REST_MS, RETRY_MS) };
    match f.run {
        Run::Closed if go => Step::Open(true),
        Run::Closed if f.seen && !f.poster => Step::Open(false),
        Run::Failed(Fault::Unreachable) if f.heals => {
            if go {
                Step::Stay
            } else {
                Step::Pause
            }
        }
        Run::Failed(Fault::Unreachable) if go && f.rest_ms >= retry => Step::Open(true),
        Run::Opening | Run::Playing if !go && (f.run == Run::Playing || f.wanted) => Step::Pause,
        Run::Paused if go => Step::Play,
        Run::Paused if f.rest_ms >= rest => Step::Close,
        _ => Step::Stay,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: Facts = Facts {
        run: Run::Closed,
        wanted: true,
        visible: true,
        seen: true,
        audible: false,
        poster: true,
        page: false,
        heals: false,
        rest_ms: 0.,
    };

    #[test]
    fn a_silent_film_only_plays_while_it_can_be_seen() {
        assert_eq!(next(&ON), Step::Open(true));
        let covered = Facts { seen: false, ..ON };
        assert_eq!(next(&covered), Step::Stay);
        assert_eq!(next(&Facts { run: Run::Playing, ..covered }), Step::Pause);
        assert_eq!(next(&Facts { run: Run::Paused, ..ON }), Step::Play);
        assert_eq!(next(&Facts { run: Run::Playing, ..ON }), Step::Stay);
    }

    #[test]
    fn a_film_that_is_heard_goes_on_behind_the_windows_but_not_once_hidden() {
        let heard = Facts { seen: false, audible: true, ..ON };
        assert_eq!((next(&heard), next(&Facts { run: Run::Playing, ..heard })), (Step::Open(true), Step::Stay));
        assert_eq!(next(&Facts { run: Run::Playing, visible: false, ..heard }), Step::Pause);
    }

    #[test]
    fn a_film_at_rest_gives_its_memory_back() {
        let rest = Facts { run: Run::Paused, wanted: false, ..ON };
        assert_eq!((next(&rest), next(&Facts { rest_ms: REST_MS, ..rest })), (Step::Stay, Step::Close));
        assert_eq!(next(&Facts { run: Run::Closed, ..rest }), Step::Stay);
        assert_eq!(next(&Facts { run: Run::Closed, poster: false, ..rest }), Step::Open(false), "its first picture is still to be made");
        assert_eq!(next(&Facts { run: Run::Opening, poster: false, ..rest }), Step::Stay, "opened for its picture only");
    }

    #[test]
    fn a_camera_out_of_reach_is_called_again_and_a_refusal_is_not() {
        let lost = Facts { run: Run::Failed(Fault::Unreachable), ..ON };
        assert_eq!((next(&lost), next(&Facts { rest_ms: RETRY_MS, ..lost })), (Step::Stay, Step::Open(true)));
        assert_eq!(next(&Facts { rest_ms: RETRY_MS, seen: false, ..lost }), Step::Stay);
        let own = Facts { heals: true, rest_ms: 1e9, ..lost };
        assert_eq!((next(&own), next(&Facts { seen: false, ..own })), (Step::Stay, Step::Pause), "it calls by itself until it is covered");
        for f in [Fault::Refused, Fault::Unsupported, Fault::Gone] {
            assert_eq!(next(&Facts { run: Run::Failed(f), rest_ms: 1e9, ..ON }), Step::Stay);
        }
    }

    #[test]
    fn a_page_plays_only_in_sight_and_is_kept_longer_since_it_is_slow_to_open() {
        let page = Facts { page: true, audible: true, ..ON };
        assert_eq!(next(&Facts { run: Run::Playing, seen: false, ..page }), Step::Pause);
        let rest = Facts { run: Run::Paused, wanted: false, rest_ms: REST_MS, ..page };
        assert_eq!((next(&rest), next(&Facts { rest_ms: PAGE_MS, ..rest })), (Step::Stay, Step::Close));
        let lost = Facts { run: Run::Failed(Fault::Unreachable), rest_ms: RETRY_MS, ..page };
        assert_eq!((next(&lost), next(&Facts { rest_ms: PAGE_MS, ..lost })), (Step::Stay, Step::Open(true)));
    }

    #[test]
    fn each_reason_has_its_own_answer() {
        assert_eq!(["login", "gone", "private", "runtime"].map(fault), [Fault::Refused, Fault::Gone, Fault::Gone, Fault::Unsupported]);
        assert!(["offline", "network", "timeout", "", "start 0x80004005"].iter().all(|w| fault(w) == Fault::Unreachable));
    }
}
