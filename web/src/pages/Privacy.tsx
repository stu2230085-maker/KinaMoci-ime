import policy from 'virtual:privacy'
import { Header } from '../components/Header'
import prose from '../components/Prose.module.css'
import { Reveal } from '../components/Reveal'
import styles from './Privacy.module.css'

export function Privacy() {
  return (
    <>
      <Header current="privacy" />
      <main className={styles.main}>
        <Reveal className={styles.heading}>
          <h1>プライバシーポリシー</h1>
          <p>{policy?.lead}</p>
        </Reveal>
        {policy?.sections.map(({ summary, html }, i) => (
          <Reveal key={i}>
            <div
              className={`${prose.prose} ${prose.document} ${summary ? styles.summary : ''}`}
              dangerouslySetInnerHTML={{ __html: html }}
            />
          </Reveal>
        ))}
      </main>
    </>
  )
}
