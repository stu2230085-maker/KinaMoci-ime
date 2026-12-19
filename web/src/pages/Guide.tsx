import guide from 'virtual:guide'
import { Footer } from '../components/Footer'
import { Header } from '../components/Header'
import prose from '../components/Prose.module.css'
import { Reveal } from '../components/Reveal'
import styles from './Guide.module.css'

export function Guide() {
  return (
    <>
      <Header current="guide" />
      <main className={styles.main}>
        <Reveal className={styles.heading}>
          <h1>使い方</h1>
          <p>KinaMoci {guide.version}</p>
        </Reveal>
        <Reveal order={1}>
          <nav aria-label="目次" className={styles.contents}>
            {guide.documents.map((document) => (
              <div key={document.id}>
                <a href={`#${document.id}`} className={styles.contentsTitle}>
                  {document.title}
                </a>
                <ul>
                  {document.sections.map(({ id, title }) => (
                    <li key={id}>
                      <a href={`#${id}`}>{title}</a>
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </nav>
        </Reveal>
        {guide.documents.map(({ id, title, html }) => (
          <article key={id} id={id} className={styles.document}>
            <Reveal>
              <h2>{title}</h2>
            </Reveal>
            {/* 目次から中の節へ移ったときに位置がずれるので、本文は下から出す動きを付けない */}
            <div className={`${prose.prose} ${prose.document}`} dangerouslySetInnerHTML={{ __html: html }} />
          </article>
        ))}
      </main>
      <Footer />
    </>
  )
}
