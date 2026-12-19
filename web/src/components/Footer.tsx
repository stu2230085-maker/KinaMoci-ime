import { REPOSITORY_URL } from '../../shared/releases'
import styles from './Footer.module.css'

export function Footer() {
  return (
    <footer className={styles.footer}>
      <div className={styles.inner}>
        <span className={styles.license}>
          <span className={styles.name}>KinaMoci</span>ライセンス: MIT または Apache-2.0
        </span>
        <div className={styles.links}>
          <a href="/guide">使い方</a>
          <a href="/typing">タイピング</a>
          <a href={REPOSITORY_URL}>GitHub</a>
          <a href={`${REPOSITORY_URL}/issues`}>不具合の報告</a>
          <a href={`${REPOSITORY_URL}/releases`}>リリース</a>
          <a href="/privacy">プライバシーポリシー</a>
        </div>
      </div>
    </footer>
  )
}
