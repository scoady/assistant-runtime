use crate::store::read_json;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

pub const RESOURCE_ID: &str = "assistant.runtime.design-loop";
pub const SKILL: &str = include_str!("../external_skills/design-loop/SKILL.md");

pub fn accepted(base: &Path, task_id: &str) -> bool {
    crate::store::runtime_root(base)
        .join("design-loop")
        .join(task_id)
        .join("accepted.json")
        .is_file()
}

pub fn finish(base: &Path, task_id: &str, round: u32) -> Result<String, String> {
    if !task_id.starts_with("task-")
        || !task_id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return Err("invalid queue task ID".into());
    }
    let directory = crate::store::runtime_root(base)
        .join("design-loop")
        .join(task_id);
    if !directory.join("SKILL.md").is_file() {
        return Err("no design loop handoff exists for this task".into());
    }
    let receipt = directory.join("accepted.json");
    if receipt.is_file() {
        return std::fs::read_to_string(receipt).map_err(|err| err.to_string());
    }
    let round_file = format!("round-{round:02}/round.json");
    let report = check(
        &directory.join("objective.json"),
        &directory.join(&round_file),
    )?;
    let mut report: serde_json::Value = serde_json::from_str(&report).map_err(|e| e.to_string())?;
    report["task_id"] = task_id.into();
    report["accepted_round"] = round_file.into();
    let temporary = directory.join(crate::store::new_runtime_id("approval"));
    crate::store::write_json(&temporary, &report)?;
    // Publish one complete receipt even when two workers finish the same task.
    let published = std::fs::hard_link(&temporary, &receipt);
    std::fs::remove_file(&temporary).map_err(|err| err.to_string())?;
    if let Err(err) = published {
        if err.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(err.to_string());
        }
    }
    std::fs::read_to_string(receipt).map_err(|err| err.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Handoff {
    pub resource: String,
    pub evidence_directory: String,
    pub instructions_file: String,
    pub verify: String,
}

pub fn prepare(base: &Path, task_id: &str) -> Result<Handoff, String> {
    let evidence_directory = format!(".runtime/design-loop/{task_id}");
    let directory = base.join(&evidence_directory);
    std::fs::create_dir_all(&directory).map_err(|err| err.to_string())?;
    let instructions_file = format!("{evidence_directory}/SKILL.md");
    std::fs::write(base.join(&instructions_file), SKILL).map_err(|err| err.to_string())?;
    Ok(Handoff {
        resource: RESOURCE_ID.into(),
        instructions_file,
        verify: format!("assistant-runtime runtime check-design-round {evidence_directory}/objective.json {evidence_directory}/round-00/round.json"),
        evidence_directory,
    })
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Proof {
    Interaction,
    Visual,
}

#[derive(Deserialize)]
struct Objective {
    objective: String,
    checks: Vec<Requirement>,
}

#[derive(Deserialize)]
struct Requirement {
    id: String,
    requirement: String,
    proof: Proof,
}

#[derive(Deserialize)]
struct Round {
    build: String,
    checks: Vec<Observation>,
}

#[derive(Deserialize)]
struct Observation {
    id: String,
    status: String,
    observation: String,
    build: String,
    proof: Proof,
    evidence: String,
}

fn has_artifact(directory: &Path, relative: &str) -> bool {
    let path = Path::new(relative);
    if !path
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return false;
    }
    directory.join(path).canonicalize().is_ok_and(|file| {
        file.starts_with(directory)
            && file
                .metadata()
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0)
    })
}

pub fn check(objective_path: &Path, round_path: &Path) -> Result<String, String> {
    let objective: Objective = read_json(objective_path)?.ok_or("missing objective file")?;
    let round: Round = read_json(round_path)?.ok_or("missing round file")?;
    let directory = round_path.canonicalize().map_err(|err| err.to_string())?;
    let directory = directory.parent().ok_or("missing round directory")?;
    if objective.objective.trim().is_empty()
        || objective.checks.is_empty()
        || round.build.trim().is_empty()
    {
        return Err("provide an objective, at least one requirement and a tested build".into());
    }
    let mut required = BTreeMap::new();
    for check in &objective.checks {
        if check.id.trim().is_empty()
            || check.requirement.trim().is_empty()
            || required.insert(&check.id, &check.proof).is_some()
        {
            return Err(format!(
                "invalid or duplicate objective check: {}",
                check.id
            ));
        }
    }
    let mut seen = BTreeSet::new();
    let mut errors = Vec::new();
    for entry in &round.checks {
        let id = &entry.id;
        let expected = required
            .get(id)
            .ok_or_else(|| format!("unexpected check: {id}"))?;
        if !seen.insert(id) {
            return Err(format!("duplicate round check: {id}"));
        }
        if entry.status != "pass" {
            errors.push(format!("{id}: {}", entry.status));
        } else if entry.build != round.build
            || **expected != entry.proof
            || entry.observation.trim().is_empty()
            || !has_artifact(directory, &entry.evidence)
        {
            errors.push(format!(
                "{id}: verify build, proof type, observation and local evidence file"
            ));
        }
    }
    for id in required.keys() {
        if !seen.contains(id) {
            errors.push(format!("{id}: missing"));
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    Ok(serde_json::json!({
        "schema": "assistant.runtime.design_loop.result.v1",
        "objective": objective.objective,
        "build": round.build,
        "checks_passed": seen.len(),
        "evidence_record_complete": true
    })
    .to_string())
}
