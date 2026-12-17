use crate::career_background::CareerBackground;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub id: String,
    pub match_name: String,
    pub full_name: String,
    pub date_of_birth: String,
    pub nationality: String,
    #[serde(default)]
    pub football_nation: String,
    #[serde(default)]
    pub birth_country: Option<String>,
    #[serde(default)]
    pub media: PlayerMedia,

    pub position: Position,

    // The player's natural/preferred position (never changed by formation logic)
    #[serde(default)]
    pub natural_position: Position,

    // Alternate positions this player can also play (with reduced effectiveness)
    #[serde(default)]
    pub alternate_positions: Vec<Position>,

    #[serde(default)]
    pub footedness: Footedness,

    #[serde(default = "default_weak_foot")]
    pub weak_foot: u8,

    // Core attributes 0-100
    pub attributes: PlayerAttributes,

    // Dynamic match/season values
    pub condition: u8, // 0-100 (short-term energy; depletes during matches, recovers daily)
    pub morale: u8,    // 0-100
    /// Long-term physical shape (0–100). Determines how fast condition depletes and
    /// recovers, and modulates injury risk. Changes slowly over weeks.
    #[serde(default = "default_fitness")]
    pub fitness: u8,

    pub injury: Option<Injury>,
    /// Matches of his club this player must still miss after a sending-off (Run F4.2). Counted down
    /// by the club's matches, not by days; 0 = available. Unlike an injury nothing shortens it.
    #[serde(default)]
    pub suspended_matches: u8,
    pub team_id: Option<String>,
    #[serde(default)]
    pub retired: bool,
    #[serde(default)]
    pub squad_role: SquadRole,

    // Traits / flairs derived from attributes
    #[serde(default)]
    pub traits: Vec<PlayerTrait>,

    // Derived ratings (set by ofm_core, backend is source of truth)
    /// Position-weighted overall rating (1–99). Computed from natural position.
    #[serde(default)]
    pub ovr: u8,
    /// Player's ceiling rating (1–99). Set at generation; higher than ovr for young players.
    #[serde(default)]
    pub potential: u8,

    // Contract & value
    //
    // A player's contract is not a field. It is the latest entry in `movement_history`
    // (see `contract_ledger`): read it with `wage()`, `contract_start()` and
    // `contract_end()`, and change it by recording a movement. The ledger still writes
    // `wage`, `contract_start` and `contract_end` when a player is serialized, so the
    // frontend and the save columns keep the shape they always had.
    pub market_value: u64,

    // Season stats
    pub stats: PlayerSeasonStats,

    // Career history
    pub career: Vec<CareerEntry>,
    /// Every move and every contract. Flattened so the wire and the saves keep their
    /// keys: it reads and writes `movement_history`, `wage`, `contract_start` and
    /// `contract_end` itself.
    #[serde(flatten)]
    pub movement_history: crate::contract_ledger::MovementLedger,

    // Individual training focus override (takes priority over group and team default)
    #[serde(default)]
    pub training_focus: Option<crate::team::TrainingFocus>,

    // Transfer status
    #[serde(default)]
    pub transfer_listed: bool,
    #[serde(default)]
    pub loan_listed: bool,
    #[serde(default)]
    pub transfer_offers: Vec<TransferOffer>,
    #[serde(default)]
    pub loan_offers: Vec<LoanOffer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_loan: Option<ActiveLoan>,
    #[serde(default)]
    pub morale_core: PlayerMoraleCore,

    /// Jersey/squad number (1–99). None means unassigned.
    #[serde(default)]
    pub jersey_number: Option<u8>,

    /// Where the facts about this player came from, for what a profile may state as fact.
    #[serde(default)]
    pub provenance: PlayerProvenance,

    /// What an imported source records of his past: shown on his profile, read by nothing the
    /// game simulates. `None` for a generated player and for a source that records nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<CareerBackground>,

    /// What `market_value` was last set against, so the next season's revaluation can move it by
    /// what the player has become since. `None` until the first valuation pass anchors it (a save
    /// from before the field existed, a player no creator anchored).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_basis: Option<ValueBasis>,
}

/// The state in which a player's market value was last set: the market value itself, the rating,
/// ceiling and age he had then, and when and under which model it was last revalued.
///
/// A revaluation moves `market_value` by the world's value scale between this state and the one the
/// player is in now, then replaces the basis with the new state. Kept per player because the value
/// of a player who has not been revalued yet cannot be told from his rating and age alone: a
/// world's values are carried, not recomputed from a formula.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueBasis {
    /// The market value the player had when this basis was taken. If his `market_value` no longer
    /// equals it, something priced him since and the basis is out of date.
    pub value: u64,
    pub ovr: u8,
    pub potential: u8,
    /// Whole years old when the basis was taken.
    pub age: i32,
    /// The calendar year of the season's end that last revalued him; 0 when he has only been
    /// anchored. A season's end revalues him once, however many times it is run. A year, not the
    /// user's league label: labels differ between leagues, so a change of club could repeat one.
    #[serde(default)]
    pub revalued_year: u32,
    /// The valuation model the basis was taken under (the value scale's version, 0 for the native
    /// formula). A basis of another model is re-anchored, never carried across.
    #[serde(default)]
    pub model: u32,
}

/// What is known of a player's career before this game's own records begin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EarlierCareer {
    /// Whatever his `career` holds: seasons a world generator wrote (each flagged `synthetic`),
    /// seasons a world file authored, or the game's own. This is the reading of every save written
    /// before provenance existed, and it is deliberately not a claim that they are real.
    #[default]
    Generated,
    /// A real player whose source has no record of his earlier career. Nothing before the game's own
    /// seasons is known about him and none is invented: no clubs, years, appearances or trophies.
    Unavailable,
}

/// A club that owns a player's contract but is not part of the simulated world.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutsideOwner {
    /// The source's identifier of the club (never a team of the world).
    pub club_id: String,
    pub club_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PlayerProvenance {
    #[serde(default)]
    pub earlier_career: EarlierCareer,
    /// The source records this player as owned by a club outside the world and playing here. He is
    /// the borrower's player in the game (no loan can return him to a club that does not exist);
    /// the owner's identity is kept so a profile can say what the source says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside_owner: Option<OutsideOwner>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PlayerMedia {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Position {
    #[default]
    Goalkeeper,
    Defender,
    Midfielder,
    Forward,
    RightBack,
    CenterBack,
    LeftBack,
    RightWingBack,
    LeftWingBack,
    DefensiveMidfielder,
    CentralMidfielder,
    AttackingMidfielder,
    RightMidfielder,
    LeftMidfielder,
    RightWinger,
    LeftWinger,
    Striker,
}

impl Position {
    /// Every role a player in this position may be given, `Standard` first.
    ///
    /// This is the canonical backend table. It lived in the Tauri command layer,
    /// which put it out of reach of anything below the commands — so a second
    /// backend copy was the only way for `ofm_core` to assign a role, and there
    /// were already two more (the engine's own mirror, which the crate-boundary
    /// rule requires, and `src/lib/playerRoles.ts` on the front end). Which
    /// roles a position admits is a property of the two types, in the same way
    /// `TrainingSchedule::is_training_day` is a property of a schedule, so it
    /// belongs here where every layer can reach it.
    ///
    /// **The front-end mirror must stay in lock-step, and nothing checks that
    /// mechanically.** `role_valid_for_position_matches_canonical_table` in
    /// `commands/squad.rs` pins this table to a literal copy of it, and
    /// `src/lib/playerRoles.test.ts` pins the TypeScript mirror to its own; no
    /// test compares the two. Change one side, change the other.
    ///
    /// The four coarse buckets are the legacy position groups, and they admit
    /// every role of every granular position beneath them — a squad generated
    /// today is entirely coarse (`generation.rs` hands out `Goalkeeper`,
    /// `Defender`, `Midfielder`, `Forward` and nothing finer), so these are the
    /// arms that get the most use, not the least.
    pub fn valid_roles(&self) -> &'static [crate::team::PlayerRole] {
        use crate::team::PlayerRole as R;
        match self {
            Position::Goalkeeper => &[R::Standard, R::BallPlayingKeeper, R::SweeperKeeper],
            Position::CenterBack => &[R::Standard, R::Stopper, R::CoverCB, R::BallPlayingCB],
            Position::RightBack
            | Position::LeftBack
            | Position::RightWingBack
            | Position::LeftWingBack => &[
                R::Standard,
                R::AttackingFB,
                R::DefensiveFB,
                R::InvertedFB,
                R::WingBack,
            ],
            Position::DefensiveMidfielder => &[
                R::Standard,
                R::AnchorMan,
                R::BallWinner,
                R::DeepLyingPlaymaker,
            ],
            Position::CentralMidfielder => &[R::Standard, R::BoxToBox, R::Carrilero, R::Mezzala],
            Position::AttackingMidfielder => &[R::Standard, R::AdvancedPlaymaker, R::ShadowStriker],
            Position::RightMidfielder
            | Position::LeftMidfielder
            | Position::RightWinger
            | Position::LeftWinger => &[
                R::Standard,
                R::WideForward,
                R::InsideForward,
                R::InvertedWinger,
            ],
            Position::Striker => &[
                R::Standard,
                R::Poacher,
                R::TargetMan,
                R::DeepLyingForward,
                R::False9,
                R::PressingForward,
                R::CompleteForward,
            ],
            // Coarse buckets: the union of the granular positions they cover.
            Position::Defender => &[
                R::Standard,
                R::Stopper,
                R::CoverCB,
                R::BallPlayingCB,
                R::AttackingFB,
                R::DefensiveFB,
                R::InvertedFB,
                R::WingBack,
            ],
            Position::Midfielder => &[
                R::Standard,
                R::AnchorMan,
                R::BallWinner,
                R::DeepLyingPlaymaker,
                R::BoxToBox,
                R::Carrilero,
                R::Mezzala,
                R::AdvancedPlaymaker,
                R::ShadowStriker,
                R::WideForward,
                R::InsideForward,
                R::InvertedWinger,
            ],
            Position::Forward => &[
                R::Standard,
                R::WideForward,
                R::InsideForward,
                R::InvertedWinger,
                R::Poacher,
                R::TargetMan,
                R::DeepLyingForward,
                R::False9,
                R::PressingForward,
                R::CompleteForward,
            ],
        }
    }

    /// Whether this position admits that role. See [`Position::valid_roles`].
    pub fn admits_role(&self, role: &crate::team::PlayerRole) -> bool {
        self.valid_roles().contains(role)
    }

    pub fn is_legacy_bucket(&self) -> bool {
        matches!(
            self,
            Position::Goalkeeper | Position::Defender | Position::Midfielder | Position::Forward
        )
    }

    pub fn to_group_position(&self) -> Position {
        match self {
            Position::Goalkeeper => Position::Goalkeeper,
            Position::Defender
            | Position::RightBack
            | Position::CenterBack
            | Position::LeftBack
            | Position::RightWingBack
            | Position::LeftWingBack => Position::Defender,
            Position::Midfielder
            | Position::DefensiveMidfielder
            | Position::CentralMidfielder
            | Position::AttackingMidfielder
            | Position::RightMidfielder
            | Position::LeftMidfielder => Position::Midfielder,
            Position::Forward
            | Position::RightWinger
            | Position::LeftWinger
            | Position::Striker => Position::Forward,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Footedness {
    Left,
    #[default]
    Right,
    Both,
}

/// How a player at a club stands with its lists. Contractual ownership, the club he plays for and
/// an active loan are separate facts (`contract_club_id`, `team_id`, `active_loan`); this is only
/// which list the club has put him on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SquadRole {
    /// On the club's registered senior list: at most 30 places, held against signings. He is the
    /// match-day pool, and the squad floor and the planning model count him.
    #[default]
    Senior,
    /// In the club's academy: held to the academy's age limit, outside the senior list.
    Youth,
    /// Under contract with the club and part of it, but not on its registered senior list: a
    /// player of senior age whom the club's 30 places leave out. He keeps his contract, his wage
    /// and his value, and the club still owns him, so he can be sold, loaned or re-registered; what
    /// he cannot do is play for the first team until a place is free. He is not an academy player
    /// and never becomes one: the academy's age limit applies to the academy only.
    Unregistered,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerAttributes {
    // Physical
    pub pace: u8,
    pub stamina: u8,
    pub strength: u8,
    #[serde(default = "default_attr")]
    pub agility: u8,

    // Technical
    pub passing: u8,
    pub shooting: u8,
    pub tackling: u8,
    pub dribbling: u8,
    pub defending: u8,

    // Mental
    pub positioning: u8,
    pub vision: u8,
    pub decisions: u8,
    #[serde(default = "default_attr")]
    pub composure: u8,
    #[serde(default = "default_attr")]
    pub aggression: u8,
    #[serde(default = "default_attr")]
    pub teamwork: u8,
    #[serde(default = "default_attr")]
    pub leadership: u8,

    // Goalkeeper
    #[serde(default = "default_attr")]
    pub handling: u8,
    #[serde(default = "default_attr")]
    pub reflexes: u8,
    #[serde(default = "default_attr")]
    pub aerial: u8,
}

fn default_attr() -> u8 {
    50
}

/// The range a weak-foot skill is held to. `Player::weak_foot` is a bare `u8`, so
/// nothing in the type stops a 0 or a 200; the rating clamps to this, and package
/// validation refuses a value outside it, from the one definition.
pub const WEAK_FOOT_MIN: u8 = 1;
pub const WEAK_FOOT_MAX: u8 = 5;

fn default_weak_foot() -> u8 {
    2
}

fn default_fitness() -> u8 {
    75
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Injury {
    pub name: String,
    pub days_remaining: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum PlayerIssueCategory {
    Contract,
    PlayingTime,
    Morale,
}

/// From this severity a grievance counts against a player's mood and halves what lifts it.
pub const GRIEVANCE_SEVERITY: u8 = 50;
/// From this severity no kind word lifts him at all.
pub const SERIOUS_GRIEVANCE_SEVERITY: u8 = 75;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlayerIssue {
    pub category: PlayerIssueCategory,
    pub severity: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct RecentTreatmentMemory {
    pub action_key: String,
    pub times_recently_used: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum PlayerPromiseKind {
    PlayingTime,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum RenewalSessionStatus {
    #[default]
    Idle,
    Open,
    Agreed,
    Blocked,
    Stalled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum RenewalSessionOutcome {
    #[default]
    None,
    AcceptedByManager,
    AcceptedByAssistant,
    RejectedByPlayer,
    BlockedByManager,
    Stalled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ContractExitIntent {
    LetExpire {
        set_on: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ContractRenewalState {
    pub status: RenewalSessionStatus,
    pub manager_blocked_until: Option<String>,
    pub last_attempt_date: Option<String>,
    pub last_assistant_attempt_date: Option<String>,
    pub last_outcome: Option<RenewalSessionOutcome>,
    pub conversation_round: u8,
    pub exit_intent: Option<ContractExitIntent>,
    /// The expiry warning the manager has dealt with (answered the player's message, opened
    /// renewal talks, or chosen to carry on), as `"{contract end}|{stage}"`. The key holds the
    /// contract and the stage, so a later stage, or the next contract, warns again; the same one
    /// does not interrupt the advance a second time.
    pub warning_handled: Option<String>,
}

impl Default for ContractRenewalState {
    fn default() -> Self {
        Self {
            status: RenewalSessionStatus::Idle,
            manager_blocked_until: None,
            last_attempt_date: None,
            last_assistant_attempt_date: None,
            last_outcome: None,
            conversation_round: 0,
            exit_intent: None,
            warning_handled: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PlayerPromise {
    pub kind: PlayerPromiseKind,
    pub matches_remaining: u8,
}

impl Default for PlayerPromise {
    fn default() -> Self {
        Self {
            kind: PlayerPromiseKind::PlayingTime,
            matches_remaining: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PlayerMoraleCore {
    pub manager_trust: u8,
    /// The manager the trust was built with. Trust is a relationship with a person, so a manager
    /// who takes over does not inherit it: it starts neutral for him. `None` is a save from before
    /// ownership was recorded, or a player nobody has managed yet: unknown, and read as neutral by
    /// a manager arriving.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trust_with: Option<String>,
    pub unresolved_issue: Option<PlayerIssue>,
    pub recent_treatment: Option<RecentTreatmentMemory>,
    pub pending_promise: Option<PlayerPromise>,
    pub talk_cooldown_until: Option<String>,
    pub renewal_state: Option<ContractRenewalState>,
    /// What the signing club promised in order to land him: not to stand in the way of a
    /// suitable move later. Stored here, with the rest of what he remembers about his manager,
    /// so it persists in the same JSON column and old saves read it as `None`.
    pub stepping_stone_promise: Option<SteppingStonePromise>,
    /// Contract talks with clubs while he has none. Kept here, in the JSON column that already
    /// holds the rest of his morale record, so a save written mid-negotiation reloads intact and
    /// an older save reads it as empty.
    pub free_agent_talks: Vec<crate::free_agent_talk::FreeAgentTalk>,
    /// How much he has played for the club he is at, as recorded since the game began keeping it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub familiarity: Option<crate::dynamics::ClubFamiliarity>,
}

impl Default for PlayerMoraleCore {
    fn default() -> Self {
        Self {
            manager_trust: 50,
            trust_with: None,
            unresolved_issue: None,
            recent_treatment: None,
            pending_promise: None,
            talk_cooldown_until: None,
            renewal_state: None,
            stepping_stone_promise: None,
            free_agent_talks: Vec::new(),
            familiarity: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SteppingStonePromiseStatus {
    /// The club is still bound by it.
    #[default]
    Active,
    /// He was sold to a club that met the terms of the promise.
    Fulfilled,
    /// It ran out without the club ever blocking a suitable move.
    Lapsed,
    /// The club turned away a suitable offer while bound by it.
    Breached,
}

/// A promise not to obstruct a suitable future transfer.
///
/// Measurable terms: from `protected_from` until `expires_on`, an offer is *suitable* when the
/// bidder's reputation is at least `min_buyer_reputation` and the fee is at least
/// `min_fee_pct_of_value` per cent of his market value on the day. Refusing a suitable offer
/// breaches the promise; selling to a suitable bidder fulfils it; running out unbroken lapses it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SteppingStonePromise {
    pub club_id: String,
    /// `YYYY-MM-DD`.
    pub made_on: String,
    /// Before this date the club is not yet bound: a player who has just arrived is not owed an
    /// immediate exit.
    pub protected_from: String,
    pub expires_on: String,
    pub min_buyer_reputation: u32,
    pub min_fee_pct_of_value: u8,
    pub status: SteppingStonePromiseStatus,
    pub resolved_on: Option<String>,
}

impl Default for SteppingStonePromise {
    fn default() -> Self {
        Self {
            club_id: String::new(),
            made_on: String::new(),
            protected_from: String::new(),
            expires_on: String::new(),
            min_buyer_reputation: 0,
            min_fee_pct_of_value: 80,
            status: SteppingStonePromiseStatus::Active,
            resolved_on: None,
        }
    }
}

fn default_transfer_offer_status() -> TransferOfferStatus {
    TransferOfferStatus::Pending
}

fn default_transfer_offer_date() -> String {
    String::new()
}

fn default_transfer_offer_round() -> u8 {
    0
}

fn default_loan_offer_round() -> u8 {
    0
}

fn default_loan_offer_status() -> LoanOfferStatus {
    LoanOfferStatus::Pending
}

fn default_loan_offer_date() -> String {
    String::new()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PlayerSeasonStats {
    pub appearances: u32,
    pub goals: u32,
    pub assists: u32,
    pub clean_sheets: u32,
    pub yellow_cards: u32,
    pub red_cards: u32,
    pub avg_rating: f32,
    /// Matches that fed `avg_rating`; appearances below the rating threshold
    /// and matches from before ratings existed are not among them.
    pub rated_appearances: u32,
    pub minutes_played: u32,
    /// Days spent injured this season. Feeds the season's development.
    #[serde(default)]
    pub injured_days: u32,
    pub shots: u32,
    pub shots_on_target: u32,
    pub passes_completed: u32,
    pub passes_attempted: u32,
    pub tackles_won: u32,
    pub interceptions: u32,
    pub fouls_committed: u32,
    /// Minutes of `minutes_played` whose shots, passes, tackles, interceptions and fouls were
    /// recorded. A match the full engine played records them; a dormant club's lightweight match
    /// records goals, assists, cards and ninety minutes and nothing else, so its minutes are not
    /// here. A per-90 rate read over `minutes_played` would show those players with measured-looking
    /// zeros (F5.1); read it over this instead.
    #[serde(default)]
    pub detail_minutes_played: u32,
}

impl PlayerSeasonStats {
    /// A save from before `detail_minutes_played` existed has counters and no record of which
    /// minutes they cover. Where any detail counter is non-zero the detail was recorded for every
    /// minute (a lightweight season never writes one), so the minutes are the whole season's.
    /// Idempotent, and a no-op once the field is set.
    pub fn backfill_detail_minutes(&mut self) {
        let has_detail = self.shots > 0
            || self.passes_attempted > 0
            || self.tackles_won > 0
            || self.interceptions > 0
            || self.fouls_committed > 0;
        if self.detail_minutes_played == 0 && has_detail {
            self.detail_minutes_played = self.minutes_played;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CareerEntry {
    pub season: u32,
    pub team_id: String,
    pub team_name: String,
    pub appearances: u32,
    pub goals: u32,
    pub assists: u32,
    /// True when the world generator made this season up (`history_generation`) rather than it
    /// being played in this game or authored in a world file. A player is shown at his current club
    /// for every past season of a generated history, with invented appearances; this flag is the
    /// only thing that tells that apart from a real record. Absent in older saves, which therefore
    /// read as not synthetic: they cannot be told apart after the fact.
    #[serde(default)]
    pub synthetic: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlayerMovementKind {
    PermanentTransfer,
    LoanStart,
    LoanReturn,
    LoanToBuy,
    FreeAgentSigning,
    Released,
    /// A new agreement with the club he is already at.
    Renewal,
    Retired,
    /// The contract in force when a career opened, or made from a save that
    /// predates the ledger.
    InitialContract,
    /// An AI club registered this senior with its academy to make a place for a signing. The
    /// club is the same on both sides and nothing about his contract changes; the entry exists so
    /// the club's per-season allowance of such moves is read from what was saved, not from memory.
    AcademyReassignment,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlayerMovementEntry {
    pub date: String,
    pub kind: PlayerMovementKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_team_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_team_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_team_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_team_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fee: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loan_end_date: Option<String>,
    /// Present when this entry establishes a contract. See `contract_ledger`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract: Option<crate::contract_ledger::ContractRecord>,
    /// Present on a `Released` entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_reason: Option<crate::contract_ledger::ReleaseReason>,
}

impl PlayerMovementEntry {
    /// An entry with nothing but its date and kind; the rest is filled by struct
    /// update at the call site, so a new optional field does not touch every caller.
    pub fn new(date: impl Into<String>, kind: PlayerMovementKind) -> Self {
        Self {
            date: date.into(),
            kind,
            from_team_id: None,
            from_team_name: None,
            to_team_id: None,
            to_team_name: None,
            fee: None,
            loan_end_date: None,
            contract: None,
            release_reason: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferOffer {
    pub id: String,
    pub from_team_id: String,
    pub fee: u64,
    pub wage_offered: u32,
    #[serde(default)]
    pub last_manager_fee: Option<u64>,
    #[serde(default = "default_transfer_offer_round")]
    pub negotiation_round: u8,
    #[serde(default)]
    pub suggested_counter_fee: Option<u64>,
    #[serde(default = "default_transfer_offer_status")]
    pub status: TransferOfferStatus,
    #[serde(default = "default_transfer_offer_date")]
    pub date: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registration_date: Option<String>,
    /// Why an agreed transfer was voided at registration, rather than abandoned during talks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registration_failure_reason: Option<TransferRegistrationFailureReason>,
    /// When talks ended, for offers that were rejected or withdrawn.
    ///
    /// Distinct from `date`, which is when the offer *arrived* and is rewritten whenever a club
    /// re-opens talks — so it can never answer "how long ago was this club turned away".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_on: Option<String>,
    /// What the buyer attached to the fee. Absent in an older save, which reads as a plain fee.
    #[serde(
        default,
        skip_serializing_if = "crate::transfer_terms::TransferTerms::is_plain"
    )]
    pub terms: crate::transfer_terms::TransferTerms,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TransferOfferStatus {
    Pending,
    PendingRegistration,
    Accepted,
    Rejected,
    Withdrawn,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum TransferRegistrationFailureReason {
    InsufficientFunds,
    LoanConflict,
    PlayerUnavailable,
    RegistrationBlocked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoanOffer {
    pub id: String,
    pub from_team_id: String,
    pub parent_team_id: String,
    pub start_date: String,
    pub end_date: String,
    pub wage_contribution_pct: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buy_option_fee: Option<u64>,
    #[serde(default)]
    pub last_manager_wage_contribution_pct: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_manager_end_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_manager_buy_option_fee: Option<u64>,
    #[serde(default = "default_loan_offer_round")]
    pub negotiation_round: u8,
    #[serde(default)]
    pub suggested_wage_contribution_pct: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_end_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_buy_option_fee: Option<u64>,
    #[serde(default = "default_loan_offer_status")]
    pub status: LoanOfferStatus,
    #[serde(default = "default_loan_offer_date")]
    pub date: String,
    /// When talks ended, for offers that were rejected or withdrawn. See
    /// [`TransferOffer::closed_on`] for why `date` cannot serve this purpose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_on: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum LoanOfferStatus {
    Pending,
    PendingRegistration,
    Accepted,
    Rejected,
    Withdrawn,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveLoan {
    pub parent_team_id: String,
    pub loan_team_id: String,
    /// Name of the borrower when it is not a club of the world (a loan imported from a save to a
    /// club the world does not contain), so the interface can still say where he is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loan_team_name: Option<String>,
    pub start_date: String,
    pub end_date: String,
    pub wage_contribution_pct: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buy_option_fee: Option<u64>,
    #[serde(default)]
    pub loan_start_minutes: u32,
    #[serde(default)]
    pub loan_start_appearances: u32,
    #[serde(default)]
    pub development_reported_minutes: u32,
    #[serde(default)]
    pub development_reported_appearances: u32,
    /// Where the terms above (end, wage share, option) come from. Absent in saves written before it
    /// existed, which read as `Unrecorded`.
    #[serde(default)]
    pub terms_source: LoanTermsSource,
    /// Whether the parent club holds a place on its senior list for his return. It does, as a rule:
    /// a senior's place is kept while he is away, so the club cannot fill it and be over the limit
    /// the day he comes back. A club whose list could not hold every place it had promised (a world
    /// that opened over the limit) gives up the weakest of them here instead of cancelling the loan
    /// or touching his registration with the borrower: he comes back as a senior if a place is free
    /// then, unregistered if not. Absent in older saves, which read as held.
    #[serde(default = "return_place_is_held", skip_serializing_if = "is_true")]
    pub return_place_held: bool,
}

fn return_place_is_held() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}

/// How much is known about a loan's terms. A profile must not present an estimate as a contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoanTermsSource {
    /// Nobody recorded it: every loan of a save written before this field.
    #[default]
    Unrecorded,
    /// Agreed inside the game, by a negotiation or an AI club's deal.
    Agreed,
    /// Read from a data source that carries the terms.
    Sourced,
    /// The source records that the player is on loan but not its terms; the importer configured them.
    Estimated,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlayerTrait {
    // Physical
    Speedster, // pace >= 85
    Tank,      // strength >= 85 && stamina >= 75
    Agile,     // agility >= 85
    Tireless,  // stamina >= 90
    // Technical
    Playmaker,    // passing >= 80 && vision >= 80
    Sharpshooter, // shooting >= 85
    Dribbler,     // dribbling >= 85
    BallWinner,   // tackling >= 80 && aggression >= 70
    Rock,         // defending >= 85 && positioning >= 75
    // Mental
    Leader,     // leadership >= 85 && teamwork >= 75
    CoolHead,   // composure >= 85 && decisions >= 80
    Visionary,  // vision >= 85
    HotHead,    // aggression >= 85 && composure < 50
    TeamPlayer, // teamwork >= 85
    // Goalkeeper
    SafeHands,       // handling >= 85 (GK only)
    CatReflexes,     // reflexes >= 85 (GK only)
    AerialDominance, // aerial >= 85
    // Combo / Special
    CompleteForward, // FWD: shooting >= 75 && dribbling >= 75 && pace >= 70 && strength >= 70
    Engine,          // MID: stamina >= 85 && pace >= 70 && teamwork >= 75
    SetPieceSpecialist, // passing >= 80 && shooting >= 75 && vision >= 75
    // Potential / Star
    Wonderkid, // age <= 20 && an S-tier ceiling (potential >= 81) && (potential - ovr) >= 14; see ofm_core::player_rating::qualifies_for_wonderkid
}

/// Derive traits purely from a player's attributes (position-independent).
pub fn compute_traits(attrs: &PlayerAttributes, _position: &Position) -> Vec<PlayerTrait> {
    let mut traits = Vec::new();

    // Physical
    if attrs.pace >= 85 {
        traits.push(PlayerTrait::Speedster);
    }
    if attrs.strength >= 85 && attrs.stamina >= 75 {
        traits.push(PlayerTrait::Tank);
    }
    if attrs.agility >= 85 {
        traits.push(PlayerTrait::Agile);
    }
    if attrs.stamina >= 90 {
        traits.push(PlayerTrait::Tireless);
    }

    // Technical
    if attrs.passing >= 80 && attrs.vision >= 80 {
        traits.push(PlayerTrait::Playmaker);
    }
    if attrs.shooting >= 85 {
        traits.push(PlayerTrait::Sharpshooter);
    }
    if attrs.dribbling >= 85 {
        traits.push(PlayerTrait::Dribbler);
    }
    if attrs.tackling >= 80 && attrs.aggression >= 70 {
        traits.push(PlayerTrait::BallWinner);
    }
    if attrs.defending >= 85 && attrs.positioning >= 75 {
        traits.push(PlayerTrait::Rock);
    }

    // Mental
    if attrs.leadership >= 85 && attrs.teamwork >= 75 {
        traits.push(PlayerTrait::Leader);
    }
    if attrs.composure >= 85 && attrs.decisions >= 80 {
        traits.push(PlayerTrait::CoolHead);
    }
    if attrs.vision >= 85 {
        traits.push(PlayerTrait::Visionary);
    }
    if attrs.aggression >= 85 && attrs.composure < 50 {
        traits.push(PlayerTrait::HotHead);
    }
    if attrs.teamwork >= 85 {
        traits.push(PlayerTrait::TeamPlayer);
    }

    // Goalkeeper-oriented (any player with high GK stats can earn these)
    if attrs.handling >= 85 {
        traits.push(PlayerTrait::SafeHands);
    }
    if attrs.reflexes >= 85 {
        traits.push(PlayerTrait::CatReflexes);
    }
    if attrs.aerial >= 85 {
        traits.push(PlayerTrait::AerialDominance);
    }

    // Combo / Special — purely attribute-based
    if attrs.shooting >= 75 && attrs.dribbling >= 75 && attrs.pace >= 70 && attrs.strength >= 70 {
        traits.push(PlayerTrait::CompleteForward);
    }
    if attrs.stamina >= 85 && attrs.pace >= 70 && attrs.teamwork >= 75 {
        traits.push(PlayerTrait::Engine);
    }
    if attrs.passing >= 80 && attrs.shooting >= 75 && attrs.vision >= 75 {
        traits.push(PlayerTrait::SetPieceSpecialist);
    }

    traits
}

/// Prefix of the id of a player the World Cup made up to fill a thin national squad. The id is the
/// only mark: it is a plain string every save already stores, so no column or migration is needed.
pub const NATIONAL_POOL_ID_PREFIX: &str = "np-";

impl Player {
    /// Whether the player can be named in a match squad: not injured and not suspended. One
    /// predicate, so a rule that keeps a player out (an injury, a ban) cannot be applied to the
    /// lineup in one place and forgotten in another.
    pub fn can_play(&self) -> bool {
        self.injury.is_none() && self.suspended_matches == 0
    }
}

impl Player {
    /// A player invented to complete a national squad, who belongs to the national team's pool and
    /// to no club's market. Recognised by his id, or, for a save written before ids carried the
    /// prefix, by what only such a player looks like: unattached, still wearing the shirt number
    /// the generator gave him, and with no recorded movement. A released or sold player has a
    /// movement, and neither the FM24 import nor a package gives a free agent a shirt, so no
    /// player of the world matches the second test.
    pub fn is_national_pool_filler(&self) -> bool {
        self.id.starts_with(NATIONAL_POOL_ID_PREFIX)
            || (self.team_id.is_none()
                && self.jersey_number.is_some()
                && self.movement_history.is_empty())
    }

    /// Whether a club could sign him today as a free agent: unattached, not retired, and not one
    /// of the players made up for a national squad.
    pub fn is_on_free_market(&self) -> bool {
        self.team_id.is_none() && !self.retired && !self.is_national_pool_filler()
    }

    pub fn new(
        id: String,
        match_name: String,
        full_name: String,
        date_of_birth: String,
        nationality: String,
        position: Position,
        attributes: PlayerAttributes,
    ) -> Self {
        let traits = compute_traits(&attributes, &position);
        let football_nation = crate::identity::normalize_football_nation_code(&nationality);
        let birth_country = crate::identity::derive_birth_country_code(&nationality);
        Self {
            id,
            match_name,
            full_name,
            date_of_birth,
            nationality,
            football_nation,
            birth_country,
            media: PlayerMedia::default(),
            natural_position: position.clone(),
            position,
            alternate_positions: Vec::new(),
            footedness: Footedness::default(),
            weak_foot: default_weak_foot(),
            attributes,
            condition: 100,
            morale: 100,
            fitness: 75,
            injury: None,
            team_id: None,
            suspended_matches: 0,
            retired: false,
            squad_role: SquadRole::Senior,
            traits,
            ovr: 0,
            potential: 0,
            market_value: 0,
            stats: PlayerSeasonStats::default(),
            career: Vec::new(),
            movement_history: Default::default(),
            training_focus: None,
            transfer_listed: false,
            loan_listed: false,
            transfer_offers: Vec::new(),
            loan_offers: Vec::new(),
            active_loan: None,
            morale_core: PlayerMoraleCore::default(),
            jersey_number: None,
            provenance: PlayerProvenance::default(),
            background: None,
            value_basis: None,
        }
    }
}

#[cfg(test)]
mod tests {
    /// Given a save from before the field existed (a season of full-engine detail, no record of
    /// which minutes it covers), when it is backfilled, then the whole season's minutes are the
    /// detailed ones.
    #[test]
    fn a_legacy_season_with_detail_counters_is_backfilled_to_all_its_minutes() {
        let mut stats = PlayerSeasonStats {
            minutes_played: 900,
            shots: 12,
            passes_attempted: 300,
            ..Default::default()
        };
        stats.backfill_detail_minutes();
        assert_eq!(stats.detail_minutes_played, 900);
    }

    /// Given a dormant club's season (ninety minutes a match and no shots, passes or tackles),
    /// when it is backfilled, then it still has no detailed minutes: nothing is fabricated.
    #[test]
    fn a_season_of_lightweight_matches_has_no_detailed_minutes() {
        let mut stats = PlayerSeasonStats {
            minutes_played: 2_700,
            goals: 4,
            yellow_cards: 3,
            ..Default::default()
        };
        stats.backfill_detail_minutes();
        assert_eq!(stats.detail_minutes_played, 0);
    }

    /// Given a season whose detailed minutes are already recorded, when it is backfilled, then
    /// they are not overwritten (a player who moved from a dormant club to an active one keeps the
    /// minutes that were actually detailed).
    #[test]
    fn a_recorded_detail_minute_count_is_not_overwritten_by_the_backfill() {
        let mut stats = PlayerSeasonStats {
            minutes_played: 2_000,
            detail_minutes_played: 450,
            shots: 5,
            ..Default::default()
        };
        stats.backfill_detail_minutes();
        assert_eq!(stats.detail_minutes_played, 450);
    }

    use super::*;

    fn sample_attributes() -> PlayerAttributes {
        PlayerAttributes {
            pace: 70,
            stamina: 72,
            strength: 65,
            agility: 68,
            passing: 74,
            shooting: 61,
            tackling: 58,
            dribbling: 69,
            defending: 56,
            positioning: 67,
            vision: 73,
            decisions: 71,
            composure: 66,
            aggression: 54,
            teamwork: 76,
            leadership: 49,
            handling: 20,
            reflexes: 24,
            aerial: 44,
        }
    }

    #[test]
    fn player_new_defaults_footedness_and_weak_foot() {
        let player = Player::new(
            "p-001".to_string(),
            "J. Smith".to_string(),
            "John Smith".to_string(),
            "2000-01-15".to_string(),
            "GB".to_string(),
            Position::Midfielder,
            sample_attributes(),
        );

        assert_eq!(player.footedness, Footedness::Right);
        assert_eq!(player.weak_foot, 2);
        assert_eq!(player.squad_role, SquadRole::Senior);
        assert_eq!(player.squad_role, SquadRole::Senior);
    }

    #[test]
    fn position_group_conversion_maps_granular_positions_back_to_legacy_groups() {
        assert_eq!(Position::RightBack.to_group_position(), Position::Defender);
        assert_eq!(
            Position::AttackingMidfielder.to_group_position(),
            Position::Midfielder,
        );
        assert_eq!(Position::LeftWinger.to_group_position(), Position::Forward);
    }

    #[test]
    fn player_deserialization_defaults_missing_foot_fields() {
        let player: Player = serde_json::from_value(serde_json::json!({
            "id": "p-legacy",
            "match_name": "J. Legacy",
            "full_name": "John Legacy",
            "date_of_birth": "2000-01-15",
            "nationality": "GB",
            "position": "Midfielder",
            "natural_position": "Midfielder",
            "alternate_positions": [],
            "attributes": sample_attributes(),
            "condition": 100,
            "morale": 100,
            "injury": null,
            "team_id": null,
            "traits": [],
            "contract_end": null,
            "wage": 0,
            "market_value": 0,
            "stats": {},
            "career": [],
            "transfer_listed": false,
            "loan_listed": false,
            "transfer_offers": [],
            "morale_core": {}
        }))
        .expect("legacy player json should deserialize");

        assert_eq!(player.footedness, Footedness::Right);
        assert_eq!(player.weak_foot, 2);
        assert_eq!(player.natural_position, Position::Midfielder);
        assert!(!player.retired);
        assert!(player.movement_history.is_empty());
    }

    fn bare_player(id: &str) -> Player {
        Player::new(
            id.into(),
            id.into(),
            id.into(),
            "2000-01-01".into(),
            "GB".into(),
            Position::Midfielder,
            sample_attributes(),
        )
    }

    /// Given a player whose id carries the national-pool prefix
    /// When the market is asked about him
    /// Then he is a filler and not a free agent.
    #[test]
    fn a_national_pool_id_marks_a_filler_that_is_not_on_the_market() {
        let filler = bare_player("np-1234");
        assert!(filler.is_national_pool_filler());
        assert!(!filler.is_on_free_market());
    }

    /// Given an ordinary unattached player (no shirt, no history)
    /// When the market is asked about him
    /// Then he is a free agent; retired, or signed, he is not.
    #[test]
    fn an_ordinary_unattached_player_is_on_the_market_until_retired_or_signed() {
        let mut agent = bare_player("fa-1");
        assert!(agent.is_on_free_market());
        agent.retired = true;
        assert!(!agent.is_on_free_market());
        agent.retired = false;
        agent.team_id = Some("club".into());
        assert!(!agent.is_on_free_market());
    }

    /// Given a save written before filler ids carried a prefix: an unattached player still wearing
    /// the generator's shirt number with no movement history
    /// When the market is asked about him
    /// Then he is recognised as a filler, while the same player once released (a movement
    /// recorded) is a genuine free agent.
    #[test]
    fn a_filler_from_an_older_save_is_recognised_by_shirt_and_empty_history() {
        let mut legacy = bare_player("6f9619ff-8b86-d011-b42d-00c04fc964ff");
        legacy.jersey_number = Some(9);
        assert!(legacy.is_national_pool_filler());

        let mut released = legacy.clone();
        released
            .record_movement(PlayerMovementEntry::new(
                "2026-07-01",
                PlayerMovementKind::Released,
            ))
            .expect("a release is recordable");
        assert!(!released.is_national_pool_filler());
        assert!(released.is_on_free_market());
    }

    /// Given a player with an unavailable earlier career and an outside owner, and a loan whose
    /// terms are estimated,
    /// When serialised (the shape the frontend's types rely on),
    /// Then the keys and snake_case values are exactly `provenance.earlier_career`,
    /// `provenance.outside_owner` and `active_loan.terms_source`.
    #[test]
    fn provenance_and_loan_terms_source_serialise_as_the_frontend_reads_them() {
        let mut player = bare_player("p");
        player.provenance = PlayerProvenance {
            earlier_career: EarlierCareer::Unavailable,
            outside_owner: Some(OutsideOwner {
                club_id: "fm-c-1".into(),
                club_name: "Outside FC".into(),
            }),
        };
        player.active_loan = Some(ActiveLoan {
            parent_team_id: "a".into(),
            loan_team_id: "b".into(),
            loan_team_name: None,
            start_date: "2026-06-01".into(),
            end_date: "2027-06-30".into(),
            wage_contribution_pct: 0,
            buy_option_fee: None,
            loan_start_minutes: 0,
            loan_start_appearances: 0,
            development_reported_minutes: 0,
            development_reported_appearances: 0,
            terms_source: LoanTermsSource::Estimated,
            return_place_held: true,
        });

        let json = serde_json::to_value(&player).expect("serialises");

        assert_eq!(json["provenance"]["earlier_career"], "unavailable");
        assert_eq!(
            json["provenance"]["outside_owner"]["club_name"],
            "Outside FC"
        );
        assert_eq!(json["active_loan"]["terms_source"], "estimated");
    }

    /// Given the JSON of a player and a loan written before either field existed,
    /// When deserialised,
    /// Then the earlier career is the generator's reading (not "unavailable": an old save is not
    /// reclassified) and the loan's terms are unrecorded (not "agreed").
    #[test]
    fn json_from_before_provenance_reads_as_the_default() {
        let mut json = serde_json::to_value(bare_player("p")).expect("serialises");
        json.as_object_mut().expect("object").remove("provenance");
        json["active_loan"] = serde_json::json!({
            "parent_team_id": "a", "loan_team_id": "b",
            "start_date": "2025-08-01", "end_date": "2026-06-30", "wage_contribution_pct": 50
        });

        let player: Player = serde_json::from_value(json).expect("an old player still loads");

        assert_eq!(player.provenance, PlayerProvenance::default());
        assert_eq!(player.provenance.earlier_career, EarlierCareer::Generated);
        assert_eq!(
            player.active_loan.expect("the loan loads").terms_source,
            LoanTermsSource::Unrecorded
        );
    }

    /// Given a loan saved before a club could give up the place held for its loanee
    /// When it is read
    /// Then the place reads as held, and a held place is not written, so older saves load as they
    ///      always meant and new ones stay as small as before.
    #[test]
    fn a_loan_saved_before_return_places_could_be_given_up_reads_as_held() {
        let old = r#"{"parent_team_id":"a","loan_team_id":"b","start_date":"2026-08-01","end_date":"2027-06-30","wage_contribution_pct":50}"#;
        let loan: ActiveLoan = serde_json::from_str(old).expect("an old loan loads");
        assert!(loan.return_place_held);
        assert!(
            !serde_json::to_string(&loan)
                .unwrap()
                .contains("return_place_held")
        );
        let given_up = ActiveLoan {
            return_place_held: false,
            ..loan
        };
        let written = serde_json::to_string(&given_up).unwrap();
        let read: ActiveLoan = serde_json::from_str(&written).unwrap();
        assert!(!read.return_place_held);
    }
}
