//! A reader of GitHub Actions workflows, for the drift tests of `verify`. It parses the YAML
//! (yaml-rust2) and keeps what can change a command line: the keys at each level, the env
//! names, the runner of each job, every step, the events that trigger the workflow, the
//! `pull_request` trigger with its `paths:` filter, and the `push` trigger with its `branches:`.
//!
//! The values the tests compare are strings: a number or a boolean comes out as its text. A list
//! or a mapping where the reader expects a string, or a string where it expects a mapping, is an
//! error, so that a test refuses it rather than misread it.

use yaml_rust2::{Yaml, YamlLoader, yaml::Hash};

/// A workflow file.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Workflow {
    /// The top-level keys, in order.
    pub keys: Vec<String>,
    /// The names that the top-level `env:` sets.
    pub env: Vec<String>,
    /// The events that trigger the workflow, in order: the keys of `on`, its items or its text.
    pub events: Vec<String>,
    /// The keys under `on.pull_request`, empty when the workflow has no such trigger.
    pub pull_request: Vec<String>,
    /// The patterns of `on.pull_request.paths`.
    pub paths: Vec<String>,
    /// The keys under `on.push`, empty when the workflow has no such trigger.
    pub push: Vec<String>,
    /// The branches of `on.push.branches`.
    pub branches: Vec<String>,
    /// The jobs, in order.
    pub jobs: Vec<Job>,
}

/// A job.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Job {
    /// The job id.
    pub id: String,
    /// Its keys, in order.
    pub keys: Vec<String>,
    /// `runs-on:`, the label of its runner.
    pub runs_on: Option<String>,
    /// The names that its `env:` sets.
    pub env: Vec<String>,
    /// Its steps, in order.
    pub steps: Vec<Step>,
}

/// A step of a job.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Step {
    /// Its keys, in order.
    pub keys: Vec<String>,
    /// `name:`.
    pub name: Option<String>,
    /// `uses:`, without the comment that may follow it.
    pub uses: Option<String>,
    /// `run:`, as the shell receives it: a block keeps its line breaks.
    pub run: Option<String>,
    /// The inputs of `with:`, in order.
    pub with: Vec<(String, String)>,
    /// The names that its `env:` sets.
    pub env: Vec<String>,
    /// `if:`.
    pub condition: Option<String>,
}

/// Parses a workflow.
///
/// # Errors
///
/// When the text is not one YAML document, or a part of it does not have the shape a workflow
/// has; the message says where.
pub fn read(text: &str) -> Result<Workflow, String> {
    let documents = YamlLoader::load_from_str(text).map_err(|error| error.to_string())?;
    let [document] = documents.as_slice() else {
        return Err(format!("{} YAML documents, expected one", documents.len()));
    };
    let root = mapping(document, "the workflow")?;
    let mut workflow = Workflow {
        keys: keys(root, "the workflow")?,
        env: env(root, "the workflow")?,
        ..Workflow::default()
    };
    match get(root, "on") {
        Some(Yaml::Hash(on)) => {
            workflow.events = keys(on, "on")?;
            (workflow.pull_request, workflow.paths) = trigger(on, "pull_request", "paths")?;
            (workflow.push, workflow.branches) = trigger(on, "push", "branches")?;
        }
        Some(on @ Yaml::Array(_)) => workflow.events = list(on, "on")?,
        Some(on) => workflow.events = vec![scalar(on, "on")?],
        None => {}
    }
    if let Some(jobs) = get(root, "jobs") {
        for (id, job) in mapping(jobs, "jobs")? {
            let id = scalar(id, "a job id")?;
            workflow.jobs.push(read_job(id, job)?);
        }
    }
    Ok(workflow)
}

/// The keys under `on.<event>`, and the list of its `field`: both empty without the trigger.
fn trigger(on: &Hash, event: &str, field: &str) -> Result<(Vec<String>, Vec<String>), String> {
    let place = format!("on.{event}");
    let Some(trigger) = get(on, event).filter(|trigger| !trigger.is_null()) else {
        return Ok((Vec::new(), Vec::new()));
    };
    let trigger = mapping(trigger, &place)?;
    let items = match get(trigger, field) {
        Some(items) => list(items, &format!("{place}.{field}"))?,
        None => Vec::new(),
    };
    Ok((keys(trigger, &place)?, items))
}

fn read_job(id: String, job: &Yaml) -> Result<Job, String> {
    let place = format!("job {id}");
    let job = mapping(job, &place)?;
    let mut steps = Vec::new();
    if let Some(list) = get(job, "steps") {
        let Yaml::Array(list) = list else {
            return Err(format!("{place}: steps is not a list"));
        };
        for (index, step) in list.iter().enumerate() {
            steps.push(read_step(step, &format!("{place}, step {}", index + 1))?);
        }
    }
    let runs_on = get(job, "runs-on")
        .map(|label| scalar(label, &format!("{place}: runs-on")))
        .transpose()?;
    Ok(Job {
        keys: keys(job, &place)?,
        runs_on,
        env: env(job, &place)?,
        steps,
        id,
    })
}

fn read_step(step: &Yaml, place: &str) -> Result<Step, String> {
    let step = mapping(step, place)?;
    let text = |key: &str| {
        get(step, key)
            .map(|value| scalar(value, &format!("{place}: {key}")))
            .transpose()
    };
    let mut with = Vec::new();
    if let Some(inputs) = get(step, "with") {
        for (key, value) in mapping(inputs, &format!("{place}: with"))? {
            let key = scalar(key, &format!("{place}: a key of with"))?;
            let value = scalar(value, &format!("{place}: with.{key}"))?;
            with.push((key, value));
        }
    }
    Ok(Step {
        keys: keys(step, place)?,
        name: text("name")?,
        uses: text("uses")?,
        run: text("run")?,
        with,
        env: env(step, place)?,
        condition: text("if")?,
    })
}

fn get<'a>(map: &'a Hash, key: &str) -> Option<&'a Yaml> {
    map.get(&Yaml::String(key.to_owned()))
}

fn mapping<'a>(value: &'a Yaml, place: &str) -> Result<&'a Hash, String> {
    match value {
        Yaml::Hash(map) => Ok(map),
        _ => Err(format!("{place} is not a mapping")),
    }
}

fn keys(map: &Hash, place: &str) -> Result<Vec<String>, String> {
    map.keys()
        .map(|key| scalar(key, &format!("a key of {place}")))
        .collect()
}

fn env(map: &Hash, place: &str) -> Result<Vec<String>, String> {
    match get(map, "env") {
        None => Ok(Vec::new()),
        Some(env) => {
            let place = format!("{place}: env");
            keys(mapping(env, &place)?, &place)
        }
    }
}

fn list(value: &Yaml, place: &str) -> Result<Vec<String>, String> {
    match value {
        Yaml::Array(items) => items.iter().map(|item| scalar(item, place)).collect(),
        _ => Err(format!("{place} is not a list")),
    }
}

/// The text of a scalar: a string as it is, a number or a boolean as it is written.
fn scalar(value: &Yaml, place: &str) -> Result<String, String> {
    match value {
        Yaml::String(text) | Yaml::Real(text) => Ok(text.clone()),
        Yaml::Integer(number) => Ok(number.to_string()),
        Yaml::Boolean(flag) => Ok(flag.to_string()),
        _ => Err(format!("{place} is not a string")),
    }
}

#[cfg(test)]
mod tests {
    use super::{Job, Step, Workflow, read};

    const SAMPLE: &str = "\
name: sample
on:
  pull_request:
    types: [opened]
    paths:
      - \"**/*.rs\"
      - Cargo.lock
  push:
    branches: [main]
env:
  TOP: one
jobs:
  first:
    name: first job
    runs-on: ubuntu-24.04
    env:
      JOB_LEVEL: x
    steps:
      - uses: actions/checkout@abc # v1
        with:
          persist-credentials: false
          fetch-depth: 0
      - name: Install a tool
        run: |
          curl x
          run: not a key
      - run: cargo deny --locked check
          || true
      - name: Commits
        if: github.event_name == 'pull_request'
        env:
          BASE_SHA: base
        run: npx commitlint
  second:
    if: false
    steps: [{run: flow style}, {\"run\" : quoted key}]
";

    fn step(fill: impl FnOnce(&mut Step)) -> Step {
        let mut step = Step::default();
        fill(&mut step);
        step
    }

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|item| (*item).to_owned()).collect()
    }

    fn run(command: &str) -> Step {
        step(|s| {
            s.keys = strings(&["run"]);
            s.run = Some(command.to_owned());
        })
    }

    #[test]
    fn read_keeps_every_key_env_name_and_step() {
        assert_eq!(
            read(SAMPLE),
            Ok(Workflow {
                keys: strings(&["name", "on", "env", "jobs"]),
                env: strings(&["TOP"]),
                events: strings(&["pull_request", "push"]),
                pull_request: strings(&["types", "paths"]),
                paths: strings(&["**/*.rs", "Cargo.lock"]),
                push: strings(&["branches"]),
                branches: strings(&["main"]),
                jobs: vec![
                    Job {
                        id: "first".to_owned(),
                        keys: strings(&["name", "runs-on", "env", "steps"]),
                        runs_on: Some("ubuntu-24.04".to_owned()),
                        env: strings(&["JOB_LEVEL"]),
                        steps: vec![
                            step(|s| {
                                s.keys = strings(&["uses", "with"]);
                                s.uses = Some("actions/checkout@abc".to_owned());
                                s.with = vec![
                                    ("persist-credentials".to_owned(), "false".to_owned()),
                                    ("fetch-depth".to_owned(), "0".to_owned()),
                                ];
                            }),
                            step(|s| {
                                s.keys = strings(&["name", "run"]);
                                s.name = Some("Install a tool".to_owned());
                                s.run = Some("curl x\nrun: not a key\n".to_owned());
                            }),
                            // A plain scalar goes on over the next line.
                            run("cargo deny --locked check || true"),
                            step(|s| {
                                s.keys = strings(&["name", "if", "env", "run"]);
                                s.name = Some("Commits".to_owned());
                                s.condition =
                                    Some("github.event_name == 'pull_request'".to_owned());
                                s.env = strings(&["BASE_SHA"]);
                                s.run = Some("npx commitlint".to_owned());
                            }),
                        ],
                    },
                    Job {
                        id: "second".to_owned(),
                        keys: strings(&["if", "steps"]),
                        runs_on: None,
                        env: Vec::new(),
                        steps: vec![run("flow style"), run("quoted key")],
                    },
                ],
            })
        );
    }

    #[test]
    fn read_refuses_what_a_workflow_cannot_be() {
        let cases = [
            ("jobs: [a]\n", "jobs is not a mapping"),
            (
                "jobs:\n  a:\n    steps: run\n",
                "job a: steps is not a list",
            ),
            ("jobs:\n  a: [x]\n", "job a is not a mapping"),
            (
                "jobs:\n  a:\n    steps:\n      - run\n",
                "job a, step 1 is not a mapping",
            ),
            (
                "jobs:\n  a:\n    steps:\n      - run: [a, b]\n",
                "job a, step 1: run is not a string",
            ),
            (
                "jobs:\n  a:\n    steps:\n      - uses: x\n        with: [a]\n",
                "job a, step 1: with is not a mapping",
            ),
            (
                "jobs:\n  a:\n    steps:\n      - uses: x\n        with:\n          tool: [a]\n",
                "job a, step 1: with.tool is not a string",
            ),
            ("jobs:\n  a:\n    env: x\n", "job a: env is not a mapping"),
            (
                "jobs:\n  a:\n    runs-on: [macos-26, x]\n",
                "job a: runs-on is not a string",
            ),
            (
                "env: ${{ fromJSON('{}') }}\n",
                "the workflow: env is not a mapping",
            ),
            (
                "on:\n  pull_request:\n    paths: x\n",
                "on.pull_request.paths is not a list",
            ),
            (
                "on:\n  pull_request: [a]\n",
                "on.pull_request is not a mapping",
            ),
            ("on:\n  push: [a]\n", "on.push is not a mapping"),
            (
                "on:\n  push:\n    branches: main\n",
                "on.push.branches is not a list",
            ),
            ("on: [push, [a]]\n", "on is not a string"),
            ("[a]\n", "the workflow is not a mapping"),
            ("a: 1\n---\nb: 2\n", "2 YAML documents, expected one"),
        ];
        for (text, message) in cases {
            assert_eq!(read(text), Err(message.to_owned()), "{text}");
        }
        assert!(read("a: 1\na: 2\n").is_err(), "a duplicated key");
        assert!(read("a: [\n").is_err(), "not YAML");
    }

    #[test]
    fn read_takes_a_workflow_without_jobs_or_pull_request() {
        assert_eq!(
            read("on: push\n"),
            Ok(Workflow {
                keys: strings(&["on"]),
                events: strings(&["push"]),
                ..Workflow::default()
            })
        );
        assert_eq!(
            read("on: [push, workflow_dispatch]\n").map(|workflow| workflow.events),
            Ok(strings(&["push", "workflow_dispatch"]))
        );
        assert_eq!(
            read("name: x\n").map(|workflow| workflow.events),
            Ok(Vec::new())
        );
        // A push to any branch: the trigger is there, without a key or a branch.
        assert_eq!(
            read("on:\n  push:\n  workflow_dispatch:\n").map(|workflow| (
                workflow.events,
                workflow.push,
                workflow.branches
            )),
            Ok((
                strings(&["push", "workflow_dispatch"]),
                Vec::new(),
                Vec::new()
            ))
        );
        assert_eq!(
            read("on:\n  pull_request:\n").map(|workflow| workflow.pull_request),
            Ok(Vec::new())
        );
        assert_eq!(
            read("on:\n  push:\n    paths: [a]\n").map(|workflow| workflow.paths),
            Ok(Vec::new())
        );
    }
}
