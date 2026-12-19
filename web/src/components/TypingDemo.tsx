import { useInView, useReducedMotion } from 'motion/react'
import { useEffect, useRef, useState } from 'react'
import { CANDIDATES, FRAMES, STILL_FRAME, type Frame } from '../demo'
import { demoSpeed } from '../motion.config'
import styles from './TypingDemo.module.css'

/** コマを順に進める。見えていない間と「動きを減らす」設定のときは止める */
function useFrame(playing: boolean): Frame {
  const [index, setIndex] = useState(0)
  const frame = FRAMES[index]!
  useEffect(() => {
    if (!playing) return
    const timer = setTimeout(() => setIndex((index + 1) % FRAMES.length), frame.milliseconds / demoSpeed)
    return () => clearTimeout(timer)
  }, [playing, index, frame])
  return frame
}

export function TypingDemo() {
  const ref = useRef<HTMLDivElement>(null)
  const reduced = useReducedMotion() ?? false
  const visible = useInView(ref)
  const playingFrame = useFrame(visible && !reduced)
  const frame = reduced ? FRAMES[STILL_FRAME]! : playingFrame

  return (
    <div
      ref={ref}
      role="img"
      aria-label="メモ帳で打っている様子。山田さんへの短い文を、予測変換の候補を見ながら打って変換し、最後に全部選んで消し、また最初から打ち直す"
      className={styles.window}
    >
      <div className={styles.bar}>
        <span className={styles.dot} />
        <span className={styles.dot} />
        <span className={styles.dot} />
        <span className={styles.title}>無題 - メモ帳</span>
      </div>
      <div className={styles.text}>
        {frame.lines.map((text, line) => {
          const typing = line === frame.line && !frame.selected
          return (
            <div key={line} className={styles.line}>
              <span className={frame.selected ? styles.selected : undefined}>{text}</span>
              {typing && (
                <>
                  <span className={styles.composing}>
                    <span className={styles.underline}>{frame.composing}</span>
                    {frame.predictions.length > 0 && <Predictions frame={frame} />}
                  </span>
                  <span className={styles.caret} />
                </>
              )}
              {typing && frame.candidate !== null && <Candidates selected={frame.candidate} />}
            </div>
          )
        })}
      </div>
    </div>
  )
}

function Predictions({ frame }: { frame: Frame }) {
  return (
    <span className={`${styles.popup} ${styles.predictions}`}>
      {frame.predictions.map((text, i) => (
        <span key={text} className={`${styles.item} ${i === frame.picked ? styles.current : ''}`}>
          {text}
        </span>
      ))}
      <span className={styles.hint}>Tab で選ぶ</span>
    </span>
  )
}

function Candidates({ selected }: { selected: number }) {
  return (
    <div className={`${styles.popup} ${styles.candidates}`}>
      {CANDIDATES.map((text, i) => (
        <div key={text} className={`${styles.item} ${i + 1 === selected ? styles.current : ''}`}>
          <span className={styles.number}>{i + 1}</span>
          {text}
        </div>
      ))}
    </div>
  )
}
