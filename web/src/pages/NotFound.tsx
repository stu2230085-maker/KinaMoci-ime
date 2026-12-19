import { LinkButton } from '../components/Button'
import { Header } from '../components/Header'
import styles from './NotFound.module.css'

export function NotFound() {
  return (
    <>
      <Header />
      <main className={styles.main}>
        <h1>ページが見つかりません</h1>
        <LinkButton look="primary" href="/">
          トップへ
        </LinkButton>
      </main>
    </>
  )
}
