use serde_json::{json, Value};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::SystemTime,
};

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_assistant-runtime"))
        .args(args)
        .current_dir(root)
        .output()
        .unwrap()
}

#[test]
fn planner_receives_skill_and_only_complete_rounds_pass() {
    let root = std::env::temp_dir().join(format!(
        "design-loop-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let handoff = run(
        &root,
        &[
            "chat",
            "accept",
            "Review the serving selector",
            "--design-loop",
        ],
    );
    assert!(
        handoff.status.success(),
        "{}",
        String::from_utf8_lossy(&handoff.stderr)
    );
    let accepted: Value = serde_json::from_slice(&handoff.stdout).unwrap();
    assert_eq!(
        accepted["worker_handoff"]["handler_runtime"],
        "assistant.runtime.loop"
    );
    let workflow = &accepted["worker_handoff"]["design_loop"];
    let show = run(
        &root,
        &["runtime", "show-resource", "assistant.runtime.design-loop"],
    );
    let resource: Value = serde_json::from_slice(&show.stdout).unwrap();
    assert_eq!(
        fs::read_to_string(root.join(workflow["instructions_file"].as_str().unwrap())).unwrap(),
        resource["instructions"].as_str().unwrap()
    );
    let persisted: Value = serde_json::from_slice(
        &fs::read(root.join(".runtime/workers/planner/tasks.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(persisted["tasks"][0]["design_loop"], *workflow);
    let dir = root.join(workflow["evidence_directory"].as_str().unwrap());
    fs::create_dir(dir.join("round-00")).unwrap();
    fs::write(
        dir.join("objective.json"),
        json!({"objective":"Scale servings","checks":[
            {"id":"scale","requirement":"Doubling servings doubles rice","proof":"interaction"}
        ]})
        .to_string(),
    )
    .unwrap();
    let entry = json!({"id":"scale","proof":"interaction","build":"v1","observation":"Rice doubled","status":"pass","evidence":"state.json"});
    let check = |entries: Vec<Value>| {
        fs::write(
            dir.join("round-00/round.json"),
            json!({"build":"v1","checks":entries}).to_string(),
        )
        .unwrap();
        run(
            &dir,
            &[
                "runtime",
                "check-design-round",
                "objective.json",
                "round-00/round.json",
            ],
        )
        .status
        .success()
    };
    assert!(!check(vec![entry.clone()]));
    fs::write(dir.join("round-00/state.json"), r#"{"before":1,"after":2}"#).unwrap();
    assert!(check(vec![entry.clone()]));
    assert!(!check(vec![]));
    assert!(!check(vec![entry.clone(), entry.clone()]));
    for (key, value) in [
        ("build", "old"),
        ("status", "unobserved"),
        ("status", "fail"),
        ("id", "other"),
        ("proof", "visual"),
        ("evidence", "../objective.json"),
    ] {
        let mut changed = entry.clone();
        changed[key] = value.into();
        assert!(!check(vec![changed]), "{key}={value}");
    }
    let finish = [
        "chat",
        "finish-design-loop",
        accepted["queue_task"]["id"].as_str().unwrap(),
        "0",
    ];
    assert!(!run(&root, &finish).status.success());
    assert!(check(vec![entry]));
    let first = run(&root, &finish);
    assert!(first.status.success());
    assert_eq!(first.stdout, run(&root, &finish).stdout);
    let queue: Value = serde_json::from_slice(&run(&root, &["chat", "queue"]).stdout).unwrap();
    assert_eq!(queue["tasks"][0]["state"], "completed");
    fs::remove_dir_all(root).unwrap();
}
