---
name: design-loop
description: Use the planner lane to evaluate a real user journey against a repeatable visual and functional baseline.
---

# Design loop

## Before the first edit

Start from the project root. Record the deployment, source revision, asset version, fixture and normal user entry point. For a migration, first verify the destination owner, deployed revision and a successful smoke test there. Keep that evidence with the objective. If the destination is unavailable, record the missing prerequisite and pause.

Route the objective through the foreground lane once:

```sh
assistant-runtime chat accept "Playtest the defined journey and resolve observed failures" --design-loop
assistant-runtime runtime show-resource assistant.runtime.design-loop
```

Use the returned queue task ID for this run. Resume an existing task using its ID. The planner reads the bundled instructions from the resource response. Put objective.json and numbered round directories under `.runtime/design-loop/<task-id>/` in the destination project. The operator or agent with browser access performs the playtest.

Write the objective before round 0. Give each acceptance check a stable ID, an observable requirement and a proof type (visual or interaction). Specify a short route and three to five named viewpoints with viewport sizes, camera pose where applicable, fixture data and starting state. Freeze this contract across rounds. Establish a new objective if requirements change.

## Play one round

1. Run the current build through the usual entry point with a clean synthetic profile. Before acting, name the cue you see and the next result you expect. Record the action, actual result and any confusion. Distinguish skipped checks from observed failures.
2. Capture the named views under the same conditions every round. For interactions, record the input and read the resulting state from its owning system. For an external write, use an authorized staging fixture and capture its readback and retry behavior.
3. For a native 3D source, save and reopen the authored scene, inspect its layout, export the portable asset and inspect it again through the shipped web viewer. Record camera, orientation, scale, clipping and fallback behavior wherever they affect the objective.
4. Keep each round's build ID, observations and evidence files together. Compare against round 0 and the last accepted build. Identify any regression separately from a pre-existing gap. Pick the failure with the greatest user impact, make one focused change, rebuild and reload the actual target. Repeat the same route.
5. Run the evidence check below for every candidate for acceptance. A passing report means the evidence record is complete. The reviewer must also inspect the artifacts and agree they demonstrate the requirement. Finish when every check passes on one build. If round 0 passes, keep the baseline. If blocked, report the exact dependency, failed check and last observed state.

## Evidence format

Objective and round files are JSON. Each round owns its evidence files. Use relative paths within its directory. Supply a screenshot or clip for visual proof and a trace, fixture readback or recorded state comparison for interaction proof. Store redacted evidence privately with the project.

```json
{"objective":"A shopper can change the number of servings","checks":[
  {"id":"servings","requirement":"Changing servings updates the ingredient total","proof":"interaction"}
]}
```

```json
{"build":"staging-17","checks":[
  {"id":"servings","status":"pass","observation":"Changing 2 servings to 4 changed rice from 1 cup to 2 cups.","build":"staging-17","proof":"interaction","evidence":"servings-readback.json"}
]}
```

Use pass, fail or unobserved for status. Keep the objective and complete round files for audit. A missing, failed or unobserved check blocks acceptance. Save the successful JSON output with the accepted round.

```sh
assistant-runtime runtime check-design-round objective.json round-00/round.json
```

After inspecting the proof, run `assistant-runtime chat finish-design-loop <task-id> <round-number>` from the project root. This rechecks the round, records the accepted build and releases its queue slot. A retry returns the original receipt. Report the tested build, pass count, most consequential observation and a link to its proof. Include the next fix or the specific blocker for an open round.
