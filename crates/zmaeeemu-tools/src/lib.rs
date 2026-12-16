//! Deterministic frame input shared by the single and batch runners.

use anyhow::{Context, Result};
use std::collections::BTreeMap;
use zmaeeemu_core::{InputEvent, ZmaeeMachine, FRAME_MS};

#[derive(clap::Args)]
pub struct ScriptArgs {
    /// MTK key events, e.g. "5:down:13;6:up:13". Omit the frame for frame 1.
    #[arg(long)]
    keys: Option<String>,
    /// Sample touch contact changes, e.g. "10:120,160;11:128,160;12:up"
    #[arg(long)]
    touch: Option<String>,
}

pub struct InputScript {
    keys: BTreeMap<u32, Vec<InputEvent>>,
    touches: TouchScript,
    frames: u32,
}

impl ScriptArgs {
    pub fn parse_script(&self, frames: u32) -> Result<InputScript> {
        Ok(InputScript {
            keys: parse_keys(self.keys.as_deref().unwrap_or_default(), frames)?,
            touches: parse_touch(self.touch.as_deref().unwrap_or_default(), frames)?,
            frames,
        })
    }
}

impl InputScript {
    /// Replay the same sequence on every machine without consuming events.
    pub fn run(&self, machine: &mut ZmaeeMachine) {
        for frame in 1..=self.frames {
            if let Some(events) = self.keys.get(&frame) {
                for &event in events {
                    machine.queue_input(event);
                }
            }
            if let Some(&point) = self.touches.get(&frame) {
                machine.update_pointer(point);
            }
            machine.run_frame(FRAME_MS);
        }
    }
}

fn parse_keys(script: &str, frames: u32) -> Result<BTreeMap<u32, Vec<InputEvent>>> {
    let mut events = BTreeMap::<_, Vec<_>>::new();
    for entry in script
        .split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
    {
        let (prefix, code) = entry
            .rsplit_once(':')
            .with_context(|| format!("missing key code in {entry:?}"))?;
        let code = code
            .trim()
            .parse()
            .with_context(|| format!("invalid key code in {entry:?}"))?;
        let (frame, action) = match prefix.split_once(':') {
            Some((frame, action)) => (
                frame
                    .trim()
                    .parse::<u32>()
                    .with_context(|| format!("invalid frame in {entry:?}"))?,
                action,
            ),
            None => (1, prefix),
        };
        anyhow::ensure!(
            (1..=frames).contains(&frame),
            "key event frame {frame} is outside 1..={frames}"
        );
        let event = match action.trim() {
            "down" => InputEvent::KeyDown(code),
            "up" => InputEvent::KeyUp(code),
            _ => anyhow::bail!("invalid key action in {entry:?}; expected down or up"),
        };
        events.entry(frame).or_default().push(event);
    }
    Ok(events)
}

type TouchScript = BTreeMap<u32, Option<(u32, u32)>>;

fn parse_touch(script: &str, frames: u32) -> Result<TouchScript> {
    let mut touches = TouchScript::new();
    for entry in script.split(';').map(str::trim).filter(|e| !e.is_empty()) {
        let (index, value) = entry
            .split_once(':')
            .context("expected frame:x,y or frame:up")?;
        let frame = index.trim().parse()?;
        anyhow::ensure!(
            (1..=frames).contains(&frame),
            "touch frame {frame} is outside 1..={frames}"
        );
        let point = if value.trim() == "up" {
            None
        } else {
            let (x, y) = value.split_once(',').context("expected x,y")?;
            Some((x.trim().parse()?, y.trim().parse()?))
        };
        anyhow::ensure!(
            touches.insert(frame, point).is_none(),
            "duplicate touch frame {frame}"
        );
    }
    Ok(touches)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input_scripts_use_one_based_frames_and_preserve_edge_order() {
        let events = parse_keys("down:25;1:up:25;4:down:13", 4).unwrap();
        assert_eq!(events[&1], [InputEvent::KeyDown(25), InputEvent::KeyUp(25)]);
        assert!(parse_keys("0:up:1", 4).is_err());
        let touches = parse_touch("1:5,7;4:up", 4).unwrap();
        assert_eq!(touches[&1], Some((5, 7)));
        assert_eq!(touches[&4], None);
        assert!(parse_touch("1:0,1;1:up", 4).is_err());
        assert!(parse_touch("5:1,2", 4).is_err());
    }
}
