import { useState } from 'react'
import { ActionButton, LinkButton } from '../components/Button'
import { Header } from '../components/Header'
import { Reveal } from '../components/Reveal'
import { saveMapImage, type KeyLook } from '../typing/image'
import {
  countByKey,
  describeHabit,
  describeMap,
  formatDuration,
  KEYBOARD_ROWS,
  levelOf,
  loadResult,
  type TypingResult as Result,
} from '../typing/result'
import styles from './TypingResult.module.css'

/** 地図の色。少ない(0)から多い(4)へ */
const LEVELS: KeyLook[] = [
  { background: 'var(--surface)', color: 'var(--ink)' },
  { background: '#F2D4CF', color: '#2B2420' },
  { background: '#D98A80', color: '#2B2420' },
  { background: 'var(--accent-soft)', color: '#FFF8E8' },
  { background: 'var(--accent-deep)', color: '#FFF8E8' },
]

export function TypingResult() {
  const [result] = useState(loadResult)
  if (!result) {
    // 打たずに直接開いたときは、見せる結果がない
    location.replace('/typing')
    return null
  }
  const counts = countByKey(result.mistakes)
  const max = Math.max(0, ...counts.values())
  const lookOf = (key: string) => LEVELS[levelOf(counts.get(key) ?? 0, max)]!

  return (
    <>
      <Header current="typing" />
      <main className={styles.main}>
        <Reveal className={styles.title}>
          <p className={styles.done}>10 文、打ち切りました</p>
          <h1>あなたの打ち間違いの地図</h1>
          <p className={styles.note}>色が濃いキーほど、よく間違えています。</p>
        </Reveal>

        <div className={styles.summary}>
          <Reveal order={1} className={styles.mapColumn}>
            <KeyMap description={describeMap(counts)} lookOf={lookOf} />
          </Reveal>
          <Reveal order={2} className={styles.numbers}>
            <Numbers result={result} />
          </Reveal>
        </div>

        <Reveal>
          <Consent />
        </Reveal>

        <div className={styles.actions}>
          <LinkButton look="primary" href="/typing" className={styles.again}>
            もう一度
          </LinkButton>
          <ActionButton look="plain" onClick={() => void saveMapImage(lookOf)}>
            地図を画像で保存
          </ActionButton>
          <a href="/" className={styles.top}>
            トップへ
          </a>
        </div>
        <p className={styles.small}>
          送った記録の取り消しは、
          {/* 送る仕組みと一緒に作る。それまでは押せない */}
          <a aria-disabled="true">こちら</a>から。
        </p>
      </main>
    </>
  )
}

function KeyMap({ description, lookOf }: { description: string; lookOf: (key: string) => KeyLook }) {
  return (
    <div className={styles.map}>
      <div role="img" aria-label={description} className={styles.keyboard}>
        {KEYBOARD_ROWS.map((keys, row) => (
          <div key={keys} className={styles.row} style={{ paddingLeft: `calc(${row} * var(--indent))` }}>
            {Array.from(keys).map((key) => (
              <span key={key} className={styles.key} style={lookOf(key)}>
                {key}
              </span>
            ))}
          </div>
        ))}
      </div>
      <div className={styles.scale}>
        少ない
        {LEVELS.map(({ background }) => (
          <span key={background} style={{ background }} />
        ))}
        多い
      </div>
    </div>
  )
}

function Numbers({ result }: { result: Result }) {
  const habit = describeHabit(result.mistakes)
  const perMinute = result.milliseconds > 0 ? Math.round((result.kana / result.milliseconds) * 60_000) : 0
  return (
    <>
      <div className={styles.habit}>
        <span className={styles.label}>いちばんのくせ</span>
        <span className={styles.habitText}>
          {habit ? (
            <>
              {habit[0]}
              <br />
              {habit[1]}
            </>
          ) : (
            '打ち間違いなし'
          )}
        </span>
      </div>
      <div className={styles.totals}>
        <span className={styles.label}>この 10 文で</span>
        <span>
          打ち間違い <strong>{result.mistakes.length}</strong> 回
          <br />
          かかった時間 <strong>{formatDuration(result.milliseconds)}</strong>
          <br />1 分あたり <strong>{perMinute}</strong> かな
        </span>
      </div>
    </>
  )
}

/**
 * 送る前の確認。記録を送る仕組みはまだないので、「送る」は押せないままにしておく。
 * チェックの状態も、どこにも使っていない
 */
function Consent() {
  return (
    <section aria-labelledby="give" className={styles.consent}>
      <div className={styles.consentHeading}>
        <h2 id="give">送る前の確認</h2>
        <span>同意の文 版 1.0(草案)</span>
      </div>
      <p>
        結果を送ると、KinaMoci の打ち間違いの直し方を良くするために使います。送るかどうかは、あなたが決めてください。送らなくても、結果はこのまま見られます。
      </p>
      <p className={styles.warning}>研究に使えるように、公開することがあります。公開したあとは、取り消せません。</p>
      <details className={styles.details}>
        <summary>送るものと、知っておいてほしいこと</summary>
        <div className={styles.detailsBody}>
          <div>
            <h3>送るもの</h3>
            <ul>
              <li>文ごとのキーの記録(どのキーを、いつ押して、いつ離したか)</li>
              <li>OS の種類</li>
              <li>参加ごとのランダムな番号</li>
            </ul>
            <p>
              キーの記録から、打った文字はわかります。打つのは、お手本の文だけです。名前、メールアドレス、アカウントは、受け取りません。
            </p>
          </div>
          <div>
            <h3>知っておいてほしいこと</h3>
            <ul>
              <li>研究に使えるように、公開することがあります。公開したあとは、取り消せません。</li>
              <li>公開する前なら、送ったときと同じブラウザからだけ、取り消せます。</li>
              <li>受け取ってから、最長 3 年で消します(公開した分は残ります)。</li>
              <li>送るときの IP アドレスは、送りすぎを防ぐためだけに使い、1 日で消します。</li>
            </ul>
          </div>
        </div>
      </details>
      <div className={styles.checks}>
        <label>
          <input type="checkbox" />
          内容を読んで、送ることにした
        </label>
        <label>
          <input type="checkbox" />
          18 歳以上です。または、保護者の了解をもらっています
        </label>
      </div>
      <div className={styles.send}>
        <div className={styles.robot}>ロボットでないかの確認</div>
        <button type="button" disabled>
          送る
        </button>
      </div>
      <p className={styles.small}>
        詳しくは、<a href="/privacy">プライバシーポリシー</a>を見てください。
      </p>
    </section>
  )
}
