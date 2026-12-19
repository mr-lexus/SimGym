import { useText } from "./i18n"
import { type Summary, type Exercise, type Options, pct } from "./types"
import { Icon } from "./Icons"

const skills = [
  "acc-attack-200",
  "acc-hold-short",
  "acc-hold-variable",
  "acc-progressive",
  "timed-double",
  "acc-micro-15",
  "gas-open",
]
const practice: Record<string, string> = {
  SlowPress: "acc-attack-250",
  UnderPress: "acc-attack-250",
  FalseStart: "acc-reaction",
  Reaction: "acc-reaction",
  EarlyRelease: "acc-hold-long",
  LateRelease: "acc-hold-variable",
  Reapply: "acc-two-stage",
  BrakeDump: "acc-release-35",
  AbruptTail: "acc-micro-15",
  ExcessiveBrake: "timed-short",
  ThrottleLift: "gas-return",
  ExcessiveThrottle: "gas-hold",
  EarlyThrottle: "gas-open",
  Overlap: "switch-clean",
}
type Props = { summary: Summary }
export function Coach({
  simName,
  summary: s,
  exercises,
  recommend,
}: {
  simName: string
  summary: Summary
  exercises: Exercise[]
  recommend: (id: string) => void
}) {
  const tr = useText()
  const acc = s.acc!
  const [problem, count] =
    Object.entries(s.issues)
      .filter(([k]) => practice[k])
      .sort((a, b) => b[1] - a[1])[0] ?? []
  const weakest = acc.scores.reduce<number>(
    (i, score, j) => (score != null && (i < 0 || score < acc.scores[i]!) ? j : i),
    -1,
  )
  const inconsistent = (s.deviation ?? 0) >= 0.08
  const strong = weakest >= 0 && acc.scores[weakest]! >= 0.95
  const focus = problem
    ? practice[problem]
    : inconsistent || weakest < 0
      ? s.last?.acc?.profile.id
      : strong
        ? "switch-clean"
        : skills[weakest]
  const target = exercises.find((x) => x.id === focus)
  const reason = problem
    ? tr.problemCount(tr.issues[problem], count, s.attempts)
    : inconsistent
      ? tr.spreadHint(Math.round(s.deviation! * 100))
      : strong
        ? tr.strong
        : weakest >= 0
          ? tr.focus + " " + tr.skills[weakest] + " " + tr.percent(acc.scores[weakest]!)
          : s.completed
            ? tr.repeatCompare
            : tr.finishForReview
  return (
    <section className="acc-coach panel">
      <strong>
        {Math.round(s.mean * 100)}
        <small> / 100</small>
      </strong>
      <div>
        <span className="eyebrow">
          {simName} · {s.completed ? tr.meanScore : tr.noCompleted}
        </span>
        <p>{reason}</p>
      </div>
      {target && (
        <button onClick={() => recommend(target.id)}>
          <Icon name="play" size={16} /> {target.name}
        </button>
      )}
    </section>
  )
}

export function Breakdown({ summary: s }: Props) {
  const tr = useText()
  const { scores } = s.acc!
  return (
    <>
      {scores.some((v) => v != null) && (
        <details className="sg-details">
          <summary>{tr.skillScores}</summary>
          {scores.map((v, i) =>
            v == null ? null : (
              <div className="acc-skill" key={i}>
                <span>{tr.skills[i]}</span>
                <div>
                  <div style={{ width: pct(v) }} />
                </div>
                <b>{Math.round(v * 100)}</b>
              </div>
            ),
          )}
        </details>
      )}
    </>
  )
}

export function RoundList({
  summary: s,
  mode,
  name,
}: {
  summary: Summary
  name: string
  mode: Options["mode"]
}) {
  const tr = useText()
  const rounds = s.acc!.series
  if (!rounds.length) return null
  return (
    <section className="acc-rounds panel">
      <h3>{mode === "offset" ? tr.offsetCompare : tr.rounds}</h3>
      {mode === "offset" && (
        <div className="acc-timing">
          {[tr.regular, tr.early100, tr.early200].map((text, i) => {
            const block = rounds.slice(i * 5, i * 5 + 5)
            const mean = block.reduce((m, r) => m + r.accuracy, 0) / block.length
            const sd = Math.sqrt(block.reduce((m, r) => m + (r.accuracy - mean) ** 2, 0) / block.length)
            return (
              <div key={i}>
                <strong>{text}</strong>
                <span>
                  {block.length
                    ? tr.percent(mean) +
                      (" " + tr.spreadLabel + " ") +
                      Math.round(sd * 100) +
                      (" " + tr.points)
                    : tr.noAttempts}
                </span>
              </div>
            )
          })}
        </div>
      )}
      <div className="acc-round-grid">
        {rounds.map((r, i) => (
          <div key={i} className={r.passed ? "pass" : "miss"}>
            <span>
              {String(i + 1).padStart(2, "0")} ·{" "}
              {mode === "offset" ? tr.fixed(r.hold ?? 0, 1) + (" " + tr.sec) : name}
            </span>
            <b>{tr.percent(r.accuracy)}</b>
            <small>{r.issue ? tr.issues[r.issue] : r.passed ? tr.pass : tr.fail}</small>
          </div>
        ))}
      </div>
    </section>
  )
}
