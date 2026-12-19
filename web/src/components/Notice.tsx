import styles from './Notice.module.css'

/** 急ぎ打ちの記録を送れるようになる前のお知らせ。送り始めるときに外す */
export function Notice() {
  return (
    <aside aria-label="お知らせ" className={styles.notice}>
      12 月 26 日から、同意した人だけ、急ぎ打ちの記録を送れるようになります。くわしくは
      <a href="/privacy">プライバシーポリシー</a>を見てください。
    </aside>
  )
}
