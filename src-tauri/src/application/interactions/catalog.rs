//! The words the manager can choose between, as data.
//!
//! Nothing here is text a player reads. An option is an identifier; the interface turns
//! `interaction.<kind>.<topic>.<option>` into a sentence in the player's language, and the
//! backend never reads a sentence back. What an option *does* is decided from the situation the
//! backend derived and the option's `tone` and `fit`, never from anything the caller sends.
//!
//! `tone` borrows the six tones the team talk has always had, so one set of response rules
//! (personality, trust, unresolved grievances, recent treatment) serves every occasion. `fit` says
//! whether, in this situation, the words suit it: a calm word after a bad run, a harsh one after
//! a good one. A fit moves the odds of how the squad takes it and never decides the answer.

use domain::interactions::InteractionKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fit {
    /// The words suit the moment: the squad is more likely to take them well.
    Apt,
    /// Neither one thing nor the other.
    Plain,
    /// The words are wrong for the moment: the squad is more likely to take them badly.
    Misjudged,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct OptionDef {
    pub id: &'static str,
    pub tone: &'static str,
    pub fit: Fit,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct TopicDef {
    pub id: &'static str,
    /// How the moment reads for the response rules: `winning`, `losing` or `drawing`.
    pub mood: &'static str,
    pub options: &'static [OptionDef],
}

const fn o(id: &'static str, tone: &'static str, fit: Fit) -> OptionDef {
    OptionDef { id, tone, fit }
}

use Fit::{Apt, Misjudged, Plain};

pub(super) const MEETING: &[TopicDef] = &[
    TopicDef {
        id: "poorRun",
        mood: "losing",
        options: &[
            o("believe", "motivational", Apt),
            o("demand", "assertive", Plain),
            o("calm", "calm", Plain),
        ],
    },
    TopicDef {
        id: "goodRun",
        mood: "winning",
        options: &[
            o("praise", "praise", Apt),
            o("stayHungry", "assertive", Plain),
            o("warn", "disappointed", Misjudged),
        ],
    },
    TopicDef {
        id: "heavyDefeat",
        mood: "losing",
        options: &[
            o("accountable", "assertive", Apt),
            o("reset", "calm", Apt),
            o("blame", "aggressive", Misjudged),
        ],
    },
    TopicDef {
        id: "importantMatch",
        mood: "drawing",
        options: &[
            o("focus", "calm", Apt),
            o("fire", "motivational", Apt),
            o("pressure", "assertive", Plain),
        ],
    },
    TopicDef {
        id: "unrest",
        mood: "drawing",
        options: &[
            o("listen", "calm", Apt),
            o("unity", "motivational", Plain),
            o("demandUnity", "assertive", Misjudged),
        ],
    },
    TopicDef {
        id: "ambition",
        mood: "winning",
        options: &[
            o("dream", "motivational", Apt),
            o("steady", "calm", Apt),
            o("expect", "assertive", Plain),
        ],
    },
    TopicDef {
        id: "survival",
        mood: "losing",
        options: &[
            o("fight", "motivational", Apt),
            o("together", "calm", Apt),
            o("demandSurvival", "aggressive", Misjudged),
        ],
    },
    TopicDef {
        id: "focus",
        mood: "drawing",
        options: &[
            o("encourage", "motivational", Plain),
            o("standards", "assertive", Plain),
            o("steadyHands", "calm", Plain),
        ],
    },
];

pub(super) const PRE_MATCH: &[TopicDef] = &[
    TopicDef {
        id: "favourite",
        mood: "winning",
        options: &[
            o("earnIt", "assertive", Apt),
            o("trust", "calm", Plain),
            o("expectWin", "aggressive", Misjudged),
        ],
    },
    TopicDef {
        id: "underdog",
        mood: "losing",
        options: &[
            o("noPressure", "calm", Apt),
            o("believe", "motivational", Apt),
            o("mustWin", "assertive", Misjudged),
        ],
    },
    TopicDef {
        id: "even",
        mood: "drawing",
        options: &[
            o("ownGame", "calm", Apt),
            o("intensity", "motivational", Plain),
            o("takeRisks", "aggressive", Misjudged),
        ],
    },
];

pub(super) const HALF_TIME: &[TopicDef] = &[
    TopicDef {
        id: "behind",
        mood: "losing",
        options: &[
            o("patient", "calm", Apt),
            o("demandMore", "assertive", Apt),
            o("blame", "aggressive", Misjudged),
        ],
    },
    TopicDef {
        id: "level",
        mood: "drawing",
        options: &[
            o("intensity", "motivational", Apt),
            o("patientChances", "calm", Apt),
            o("sharper", "assertive", Plain),
        ],
    },
    TopicDef {
        id: "ahead",
        mood: "winning",
        options: &[
            o("keepGoing", "assertive", Apt),
            o("concentrate", "calm", Apt),
            o("enjoy", "praise", Misjudged),
        ],
    },
];

pub(super) const POST_MATCH: &[TopicDef] = &[
    TopicDef {
        id: "winExpected",
        mood: "winning",
        options: &[
            o("praise", "praise", Apt),
            o("stayHumble", "calm", Plain),
            o("moreToCome", "assertive", Plain),
        ],
    },
    TopicDef {
        id: "winSurprising",
        mood: "winning",
        options: &[
            o("proud", "praise", Apt),
            o("believe", "motivational", Apt),
            o("keepFeet", "calm", Plain),
        ],
    },
    TopicDef {
        id: "drawDisappointing",
        mood: "drawing",
        options: &[
            o("sharper", "assertive", Apt),
            o("patience", "calm", Apt),
            o("disappointed", "disappointed", Plain),
        ],
    },
    TopicDef {
        id: "drawFair",
        mood: "drawing",
        options: &[
            o("solid", "calm", Apt),
            o("praise", "praise", Plain),
            o("hungry", "motivational", Plain),
        ],
    },
    TopicDef {
        id: "lossExpected",
        mood: "losing",
        options: &[
            o("heads", "motivational", Apt),
            o("learn", "calm", Apt),
            o("blame", "disappointed", Misjudged),
        ],
    },
    TopicDef {
        id: "lossBad",
        mood: "losing",
        options: &[
            o("accountable", "assertive", Apt),
            o("reassure", "calm", Plain),
            o("harsh", "aggressive", Misjudged),
        ],
    },
];

/// The topics of an occasion that is a talk. A press conference has its own catalogue.
pub(super) fn topics(kind: InteractionKind) -> &'static [TopicDef] {
    match kind {
        InteractionKind::TeamMeeting => MEETING,
        InteractionKind::PreMatchTalk => PRE_MATCH,
        InteractionKind::HalfTimeTalk => HALF_TIME,
        InteractionKind::PostMatchTalk => POST_MATCH,
        InteractionKind::PreMatchPress | InteractionKind::PostMatchPress => &[],
    }
}

pub(super) fn topic(kind: InteractionKind, id: &str) -> Option<&'static TopicDef> {
    topics(kind).iter().find(|topic| topic.id == id)
}

/// How the manager's words land with the public, which is not how they land with the squad: a
/// press answer is judged by the stance it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stance {
    /// Modest, grateful, patient: nobody is upset by it.
    Measured,
    /// Sure of the side: lifts those who can carry it, weighs on those who cannot.
    Confident,
    /// Stands up to criticism or to the player's critics.
    Defiant,
    /// Short, closed, or dodging: the room notices.
    Closed,
    /// Open about what went wrong: accepting, detailed, apologetic.
    Candid,
    /// Names a player to the public in a good light.
    Praising,
    /// Names a player to the public and asks more of him.
    Demanding,
    /// Moves the question on without taking a side.
    Deflecting,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct PressOptionDef {
    pub id: &'static str,
    pub stance: Stance,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct PressQuestionDef {
    pub id: &'static str,
    pub options: &'static [PressOptionDef],
}

const fn p(id: &'static str, stance: Stance) -> PressOptionDef {
    PressOptionDef { id, stance }
}

use Stance::{Candid, Closed, Confident, Defiant, Deflecting, Demanding, Measured, Praising};

/// Questions asked before a match: three, all about the match to come.
pub(super) const PRE_MATCH_PRESS: &[PressQuestionDef] = &[
    PressQuestionDef {
        id: "expectation",
        options: &[
            p("respect", Measured),
            p("quality", Confident),
            p("performance", Measured),
        ],
    },
    PressQuestionDef {
        id: "opponent",
        options: &[
            p("credit", Measured),
            p("dismiss", Closed),
            p("ownFocus", Deflecting),
        ],
    },
    PressQuestionDef {
        id: "confidence",
        options: &[
            p("positive", Confident),
            p("cautious", Measured),
            p("demanding", Defiant),
        ],
    },
];

const RESULT_WIN: &[PressOptionDef] = &[
    p("humble", Measured),
    p("confident", Confident),
    p("deflect", Deflecting),
];
const RESULT_LOSS: &[PressOptionDef] = &[
    p("accept", Candid),
    p("defiant", Defiant),
    p("deflect", Deflecting),
];
const RESULT_DRAW: &[PressOptionDef] = &[
    p("fair", Measured),
    p("frustrated", Defiant),
    p("positive", Measured),
];
const FANS_WIN: &[PressOptionDef] = &[
    p("grateful", Measured),
    p("shared", Confident),
    p("deflect", Deflecting),
];
const FANS_LOSS: &[PressOptionDef] = &[
    p("apologize", Candid),
    p("patience", Measured),
    p("curt", Closed),
];
const FANS_DRAW: &[PressOptionDef] = &[
    p("appreciate", Measured),
    p("understand", Measured),
    p("curt", Closed),
];
const PLAYER_FOCUS: &[PressOptionDef] = &[
    p("praise", Praising),
    p("demanding", Demanding),
    p("deflect", Deflecting),
];
const TACTICS: &[PressOptionDef] = &[
    p("detailed", Candid),
    p("brief", Measured),
    p("evasive", Closed),
];
const AHEAD: &[PressOptionDef] = &[
    p("focused", Measured),
    p("ambitious", Confident),
    p("curt", Closed),
];

/// Questions asked after a match. Their texts are the ones the game has always had, so the same
/// ids and answer names are kept: `result`, `player_focus`, `tactics`, `fans`, `ahead`.
pub(super) fn post_match_press(variant: &str) -> Vec<PressQuestionDef> {
    let (result, fans) = match variant {
        "win" => (RESULT_WIN, FANS_WIN),
        "loss" => (RESULT_LOSS, FANS_LOSS),
        _ => (RESULT_DRAW, FANS_DRAW),
    };
    vec![
        PressQuestionDef {
            id: "result",
            options: result,
        },
        PressQuestionDef {
            id: "player_focus",
            options: PLAYER_FOCUS,
        },
        PressQuestionDef {
            id: "tactics",
            options: TACTICS,
        },
        PressQuestionDef {
            id: "fans",
            options: fans,
        },
        PressQuestionDef {
            id: "ahead",
            options: AHEAD,
        },
    ]
}
