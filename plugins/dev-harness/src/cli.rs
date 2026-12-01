use clap::{Args, Parser, Subcommand, ValueEnum};
use serde::Serialize;
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about)]
pub struct Cli {
    /// Path inside the Git worktree.
    #[arg(long, default_value = ".")]
    pub repo: PathBuf,
    /// Local session name.
    #[arg(long, default_value = "default")]
    pub session: String,
    #[command(subcommand)]
    pub action: Action,
}

#[derive(Clone, Copy, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Human,
    Assisted,
    Practice,
}

#[derive(Args)]
pub struct Settings {
    /// Preferred contribution mode for new issues.
    #[arg(long)]
    pub mode: Option<Mode>,
    /// Canonical project policy path or URL.
    #[arg(long)]
    pub policy: Option<String>,
    /// Local reference tracking the target branch.
    #[arg(long)]
    pub base: Option<String>,
    /// Preferred coaching language.
    #[arg(long)]
    pub language: Option<String>,
    /// Remove a preference (repeatable).
    #[arg(long, value_parser=["mode","policy","base","language"])]
    pub unset: Vec<String>,
    #[arg(long)]
    pub json: bool,
}

#[derive(Args)]
pub struct Policy {
    pub reference: String,
    #[arg(long)]
    pub code: Mode,
    #[arg(long, conflicts_with = "no_reviewer_required")]
    pub reviewer_required: bool,
    #[arg(long)]
    pub no_reviewer_required: bool,
    #[arg(long, value_parser=["edit","handoff"])]
    pub reviewer_before: Option<String>,
    #[arg(long)]
    pub reviewer_agreement: Option<String>,
    #[arg(long, value_parser=["confirmed","unclear"])]
    pub guidance: Option<String>,
    #[arg(long, num_args=2, value_names=["SOURCE","INSTRUCTION"], action=clap::ArgAction::Append)]
    pub rule: Vec<String>,
    #[arg(long, num_args=2, value_names=["SOURCE","INSTRUCTION"], action=clap::ArgAction::Append)]
    pub project_rule: Vec<String>,
    #[arg(long)]
    pub replace_rules: bool,
    #[arg(long)]
    pub reason: Option<String>,
}

#[derive(Subcommand)]
pub enum Action {
    /// Enable guided work and set defaults in this clone.
    Init(Settings),
    /// Show or update settings in this clone.
    Config(Settings),
    /// Resume guided work.
    Enable {
        #[arg(long)]
        json: bool,
    },
    /// Pause guided work and retain local sessions.
    Disable {
        #[arg(long)]
        json: bool,
    },
    /// Start a session for an issue.
    Start {
        issue: String,
        #[arg(long)]
        base: Option<String>,
        #[arg(long)]
        language: Option<String>,
    },
    /// Record the applicable project rules.
    Policy(Policy),
    /// Record the author's learning notes from stdin.
    Learn,
    /// Record the author's plan from stdin.
    Plan,
    /// Show the session and outstanding evidence as JSON.
    Status,
    /// Record a question from stdin before an inspection or edit.
    StepAsk {
        #[arg(value_parser=["edit","inspect"])]
        kind: String,
        #[arg(long)]
        alternative: Option<String>,
        #[arg(long)]
        evidence: Vec<String>,
        #[arg(long, default_value = "")]
        lesson: String,
    },
    /// Withdraw an unexecuted proposal.
    StepCancel,
    /// Record the author's reasoning before an edit.
    PreEdit,
    /// Record the author's reasoning before an inspection.
    StepRun,
    /// Record the observed result from stdin.
    StepResult,
    /// Record the author's interpretation and next decision.
    StepReflect,
    /// Update the target branch and retain session notes.
    RepairBase { reference: String },
    /// Register an exact verification command.
    RequireCheck {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        argv: Vec<String>,
    },
    /// Record a reason for waiving a registered check.
    WaiveCheck {
        #[arg(long)]
        reason: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        argv: Vec<String>,
    },
    /// Run a verification command in the candidate worktree.
    Verify {
        #[arg(long, default_value_t = 900)]
        timeout: u64,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        argv: Vec<String>,
    },
    /// Record three questions and evidence paths from stdin.
    Challenge,
    /// Record one answer from stdin.
    Answer {
        #[arg(value_parser=["behavior","decision","verification"])]
        dimension: String,
    },
    /// Record the assessment verdict and findings from stdin.
    Assess {
        #[arg(value_parser=["pass","revise"])]
        verdict: String,
    },
    /// Remember a draft or upstream PR URL.
    Track {
        #[arg(value_parser=["draft","upstream"])]
        role: String,
        url: String,
    },
    /// Read a tracked GitHub PR using gh.
    GithubStatus {
        #[arg(value_parser=["draft","upstream"])]
        role: String,
    },
    /// Read discussion and inline feedback from a tracked GitHub PR.
    GithubFeedback {
        #[arg(value_parser=["draft","upstream"])]
        role: String,
    },
    /// Print author-written Markdown once all evidence is current.
    Handoff {
        #[arg(long, required=true, action=clap::ArgAction::SetTrue)]
        author_reviewed: bool,
        #[arg(long)]
        evidence_url: Vec<String>,
    },
}
