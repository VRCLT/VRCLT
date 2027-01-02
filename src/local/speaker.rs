//! Speaks translations with Qwen3-TTS, run by speech.cpp on this PC. Nothing is sent out.
use super::{clone, model, store, tie_to_this_process};
use crate::config::Config;
use anyhow::{Context, Result, bail};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    time::Duration,
};
use tokio::{
    sync::{Mutex, mpsc},
    time::timeout,
};

/// The speakers of the model and the language each grew up with.
pub const SPEAKERS: [(&str, &str, &str); 9] = [
    ("sohee", "Sohee", "ko"),
    ("ono_anna", "Ono Anna", "ja"),
    ("ryan", "Ryan", "en"),
    ("aiden", "Aiden", "en"),
    ("serena", "Serena", "zh"),
    ("vivian", "Vivian", "zh"),
    ("uncle_fu", "Uncle Fu", "zh"),
    ("dylan", "Dylan", "zh"),
    ("eric", "Eric", "zh"),
];
/// A worker that says nothing for this long hangs.
const SILENT: Duration = Duration::from_secs(30);
const LOADING: Duration = Duration::from_secs(120);

/// The language as the model knows it, if it speaks it.
pub fn language(code: &str) -> Option<&'static str> {
    let base = code.split('-').next().unwrap_or(code);
    ["ko", "ja", "en", "zh", "de", "es", "fr", "it", "pt", "ru"]
        .into_iter()
        .find(|known| *known == base)
}
/// The chosen speaker, or one at home in the language.
pub fn speaker(cfg: &Config, code: &str) -> &'static str {
    let chosen = cfg.s("/local/speaker");
    let home = language(code).unwrap_or("en");
    SPEAKERS
        .iter()
        .find(|s| s.0 == chosen)
        .or_else(|| SPEAKERS.iter().find(|s| s.2 == home))
        .map_or("ryan", |s| s.0)
}
/// Whether the selected voice is one of these models, is here, and speaks the language.
pub fn speaks(cfg: &Config, code: &str) -> bool {
    let folder = cfg.models_dir();
    language(code).is_some()
        && model(cfg.local_voice()).is_some_and(|voice| {
            (voice.id != clone::MINE || clone::recorded(cfg))
                && [Some(voice), voice.runtime()]
                    .iter()
                    .flatten()
                    .all(|m| m.installed(&folder))
        })
}

/// How long the words may take, generously. After a short reply the model sometimes
/// goes on with words nobody said, so a sentence is never given much more than it needs.
pub(super) fn longest(text: &str) -> f64 {
    let letters: f64 = text
        .chars()
        .map(|c| match c {
            '0'..='9' => 0.45,
            '一'..='鿿' => 0.35,
            'ぁ'..='ヿ' | '가'..='힣' => 0.25,
            _ => 0.1,
        })
        .sum();
    (1.2 + letters).min(60.)
}
/// The words without written laughter and tears, which a voice would read out.
pub fn spoken(text: &str) -> String {
    let all: Vec<char> = text.chars().collect();
    let han = |c: &char| ('一'..='鿿').contains(c) && !matches!(c, '笑' | '泣');
    let kana = |c: &char| ('ぁ'..='ゖ').contains(c);
    all.iter()
        .enumerate()
        .filter(|(i, c)| match **c {
            'ㄱ'..='ㆎ' => false,
            // As a mark it stands alone; in 笑って, 笑顔 and 爆笑 it is a word.
            '笑' | '泣' => {
                all.get(i + 1).is_some_and(|n| han(n) || kana(n)) || *i > 0 && han(&all[i - 1])
            }
            _ => true,
        })
        .map(|(_, c)| *c)
        .collect()
}

struct Worker {
    child: Child,
    stdin: ChildStdin,
    lines: mpsc::UnboundedReceiver<String>,
    command: Vec<String>,
    requests: u64,
    /// A request whose answer nobody waited for.
    running: bool,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
/// Both directions of a conversation share one worker.
static WORKER: Mutex<Option<Worker>> = Mutex::const_new(None);

impl Worker {
    async fn start(program: &Path, command: Vec<String>) -> Result<Self> {
        let mut child = Command::new(program)
            .args(&command)
            // No window, and below normal priority so the game comes first.
            .creation_flags(0x0800_0000 | 0x0000_4000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("The local voice could not start")?;
        let stdin = child.stdin.take().context("voice input")?;
        let stdout = child.stdout.take().context("voice output")?;
        let (tx, lines) = mpsc::unbounded_channel();
        // Ends with the process, or once nobody listens.
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut worker = Self {
            child,
            stdin,
            lines,
            command,
            requests: 0,
            running: false,
        };
        tie_to_this_process(&worker.child)?;
        match worker.next(LOADING).await? {
            v if v["type"] == "ready" => Ok(worker),
            v => bail!("The local voice could not load: {}", reason(&v)),
        }
    }
    async fn next(&mut self, patience: Duration) -> Result<Value> {
        let line = timeout(patience, self.lines.recv())
            .await
            .context("The local voice stopped answering")?
            .context("The local voice stopped")?;
        serde_json::from_str(&line).context("The local voice sent an unreadable answer")
    }
    fn send(&mut self, message: &Value) -> Result<()> {
        writeln!(self.stdin, "{message}")
            .and_then(|()| self.stdin.flush())
            .context("The local voice stopped")
    }
    async fn speak(
        &mut self,
        text: &str,
        code: &str,
        speaker: &str,
        play: &mut (dyn FnMut(&[u8]) + Send),
    ) -> Result<()> {
        // The small model may be silent this long before it starts.
        let lead = if self.command.iter().any(|a| a.contains("0.6B")) {
            1.5
        } else {
            0.
        };
        if self.running {
            self.send(&json!({"type": "cancel", "id": self.requests.to_string()}))?;
        }
        self.requests += 1;
        let id = self.requests.to_string();
        self.running = true;
        self.send(&json!({
            "type": "synthesize",
            "id": id,
            "text": text,
            "voice": speaker,
            "language": language(code).context("The local voice does not speak this language")?,
            "max_seconds": longest(text) + lead,
        }))?;
        let mut begun = false;
        loop {
            let answer = self.next(SILENT).await?;
            if answer["id"] != id.as_str() {
                continue;
            }
            match answer["type"].as_str() {
                Some("chunk") => {
                    let pcm = STANDARD.decode(answer["pcm"].as_str().unwrap_or(""))?;
                    // The small model often starts with up to half a second of silence.
                    begun |= super::lane::loudest(&pcm) >= 60.;
                    if begun {
                        play(&pcm);
                    }
                }
                Some("end") => {
                    self.running = false;
                    return Ok(());
                }
                Some("progress") => {}
                _ => {
                    self.running = false;
                    bail!("The local voice could not speak: {}", reason(&answer));
                }
            }
        }
    }
}
fn reason(v: &Value) -> &str {
    v["error"]["message"].as_str().unwrap_or("unknown reason")
}

fn worker_command(cfg: &Config) -> Result<Vec<String>> {
    let voice = model(cfg.local_voice()).context("No local voice is selected")?;
    Ok(vec![
        "worker".into(),
        voice.file(&cfg.models_dir(), 0),
        "--device".into(),
        if cfg.b("/local/voice_gpu") {
            "gpu"
        } else {
            "cpu"
        }
        .into(),
    ])
}
/// Speaks `text` as 24 kHz mono 16-bit PCM, piece by piece as it is made.
/// Without text it only loads the model.
pub async fn speak(
    cfg: &Config,
    text: &str,
    code: &str,
    play: &mut (dyn FnMut(&[u8]) + Send),
) -> Result<()> {
    if cfg.local_voice() == clone::MINE {
        return clone::speak(cfg, text, code, play).await;
    }
    let command = worker_command(cfg)?;
    let runtime = store::model("speech.cpp").expect("listed");
    let program = runtime.directory(&cfg.models_dir()).join("speech.exe");
    let mut slot = WORKER.lock().await;
    speak_with(
        &mut slot,
        &program,
        command,
        text,
        code,
        speaker(cfg, code),
        play,
    )
    .await
}
async fn speak_with(
    slot: &mut Option<Worker>,
    program: &Path,
    command: Vec<String>,
    text: &str,
    code: &str,
    speaker: &str,
    play: &mut (dyn FnMut(&[u8]) + Send),
) -> Result<()> {
    let reusable = slot
        .as_mut()
        .is_some_and(|w| w.command == command && matches!(w.child.try_wait(), Ok(None)));
    if !reusable {
        *slot = None;
        *slot = Some(Worker::start(program, command).await?);
    }
    if text.trim().is_empty() {
        return Ok(());
    }
    let result = slot
        .as_mut()
        .expect("just started")
        .speak(text, code, speaker, play)
        .await;
    if slot.as_ref().is_some_and(|w| w.running) {
        // It hangs or is gone; the next sentence gets a new one.
        *slot = None;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_gets_a_speaker_at_home_in_it() {
        let mut cfg = Config::default();
        assert_eq!(speaker(&cfg, "ja"), "ono_anna");
        assert_eq!(speaker(&cfg, "ko"), "sohee");
        assert_eq!(speaker(&cfg, "zh-Hant"), "serena");
        assert_eq!(speaker(&cfg, "fr"), "ryan");
        assert_eq!(language("pt-BR"), Some("pt"));
        assert_eq!((language("yue"), language("th")), (None, None));
        cfg.data["local"]["speaker"] = "ryan".into();
        assert_eq!(speaker(&cfg, "ja"), "ryan");
        cfg.data["local"]["speaker"] = "somebody".into();
        assert_eq!(speaker(&cfg, "ja"), "ono_anna");
    }

    #[test]
    fn short_replies_stay_short_and_marks_are_not_read() {
        assert!(longest("はい。") < 2. && longest("Yeah.") < 2.);
        assert!(longest("また今度一緒に行きましょう！") > 4.);
        assert!(longest("2027年1月3日") > 4.);
        assert_eq!(longest(&"あ".repeat(1000)), 60.);
        for (written, read) in [
            ("え、本当ですか？笑", "え、本当ですか？"),
            ("行けなかった泣 また笑笑", "行けなかった また"),
            ("笑ってた。笑顔で爆笑", "笑ってた。笑顔で爆笑"),
            ("진짜요? ㅋㅋㅋ", "진짜요? "),
        ] {
            assert_eq!(spoken(written), read);
        }
    }

    /// A stand-in that follows the worker protocol of speech.cpp.
    const STAND_IN: &str = r#"
[Console]::Out.WriteLine('{"type":"ready","protocol":4}')
while ($line = [Console]::In.ReadLine()) {
    $m = $line | ConvertFrom-Json
    if ($m.type -ne 'synthesize') { continue }
    $id = $m.id
    if ($m.text -eq 'refuse') {
        [Console]::Out.WriteLine("{`"type`":`"error`",`"id`":`"$id`",`"error`":{`"message`":`"no such voice`"}}")
        continue
    }
    if ($m.text -eq 'die') { exit 3 }
    $quiet = [Convert]::ToBase64String((New-Object byte[] 960))
    $loud = [Convert]::ToBase64String([byte[]](,16 * 960))
    [Console]::Out.WriteLine("{`"type`":`"chunk`",`"id`":`"old`",`"seq`":0,`"pcm`":`"$loud`"}")
    foreach ($pcm in $quiet, $loud, $quiet) {
        [Console]::Out.WriteLine("{`"type`":`"chunk`",`"id`":`"$id`",`"seq`":0,`"pcm`":`"$pcm`"}")
    }
    [Console]::Out.WriteLine("{`"type`":`"end`",`"id`":`"$id`",`"stop`":`"complete`"}")
}
"#;

    #[tokio::test]
    async fn speech_arrives_in_pieces_and_a_broken_worker_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("worker.ps1");
        std::fs::write(&script, STAND_IN).unwrap();
        let command: Vec<String> = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]
            .into_iter()
            .map(String::from)
            .chain([script.to_string_lossy().into_owned()])
            .collect();
        let mut slot = None;
        let mut say = async |text: &str| {
            let mut pieces = Vec::new();
            let program = Path::new("powershell.exe");
            let mut play = |pcm: &[u8]| pieces.push(pcm.len());
            let result = speak_with(
                &mut slot,
                program,
                command.clone(),
                text,
                "ja",
                "ono_anna",
                &mut play,
            )
            .await;
            let process = slot.as_ref().map(|w| w.child.id());
            (result.map_err(|e| format!("{e:#}")), pieces, process)
        };
        // Loading makes no sound.
        let (loaded, pieces, first) = say("").await;
        assert_eq!((loaded, pieces.len()), (Ok(()), 0));
        // The silence before the voice is left out, the one after it is not, and
        // neither is heard from another request.
        assert_eq!(say("こんにちは").await, (Ok(()), vec![960, 960], first));
        let (refused, pieces, process) = say("refuse").await;
        assert!(refused.unwrap_err().contains("no such voice"));
        assert!(pieces.is_empty() && process == first);
        let (died, _, process) = say("die").await;
        assert!(died.is_err() && process.is_none());
        let (again, pieces, process) = say("また").await;
        assert_eq!((again, pieces), (Ok(()), vec![960, 960]));
        assert!(process.is_some() && process != first);
    }

    #[tokio::test]
    #[ignore = "requires VRCLT_MODELS with speech.cpp and the voice of VRCLT_VOICE; VRCLT_VOICE_DEVICE=cpu|gpu"]
    async fn measures_the_real_voice() {
        let mut cfg = Config::default();
        let var = |name, default: &str| std::env::var(name).unwrap_or(default.into());
        cfg.data["local"]["folder"] = var("VRCLT_MODELS", "").into();
        cfg.data["local"]["voice"] = var("VRCLT_VOICE", "qwen3-tts-0.6b").into();
        // A recording to speak like, for qwen3-tts-mine.
        cfg.data["local"]["my_voice"] = var("VRCLT_MY_VOICE", "").into();
        cfg.data["local"]["voice_gpu"] = (var("VRCLT_VOICE_DEVICE", "gpu") == "gpu").into();
        assert!(speaks(&cfg, "ja"));
        let started = std::time::Instant::now();
        speak(&cfg, "", "ja", &mut |_| ()).await.unwrap();
        println!("loaded in {:?}", started.elapsed());
        for (code, text) in [
            ("ja", "こんにちは。"),
            (
                "ja",
                "今日は寝坊して行けなかったんです。また今度一緒に行きましょう！",
            ),
            ("en", "I overslept today, so let's go together next time!"),
            ("ko", "오늘 늦잠 자서 못 갔어요. 다음에 같이 가요!"),
        ] {
            let started = std::time::Instant::now();
            let (mut first, mut bytes) = (None, 0);
            speak(&cfg, text, code, &mut |pcm| {
                first.get_or_insert(started.elapsed());
                bytes += pcm.len();
            })
            .await
            .unwrap();
            println!(
                "{code}: voice after {first:?}, {:.1} s of speech in {:?}",
                bytes as f32 / 48_000.,
                started.elapsed()
            );
            assert!(bytes > 24_000);
        }
    }
}
