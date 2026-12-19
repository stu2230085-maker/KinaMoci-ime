import { REPOSITORY_URL } from '../../shared/releases'
import styles from './Header.module.css'
import { Logo } from './Logo'
import { ThemeSwitch } from './ThemeSwitch'

export type Section = 'guide' | 'typing' | 'privacy'

interface Item {
  label: string
  href: string
  section?: Section
}

const GITHUB: Item = { label: 'GitHub', href: REPOSITORY_URL }
const PRIVACY: Item = { label: 'プライバシー', href: '/privacy', section: 'privacy' }

const TOP_ITEMS: Item[] = [
  { label: 'できること', href: '#features' },
  { label: '安心して使う', href: '#privacy' },
  { label: '入れ方', href: '#install' },
  { label: '更新情報', href: '#news' },
  { label: 'よくある質問', href: '#faq' },
  PRIVACY,
  GITHUB,
]

const PAGE_ITEMS: Item[] = [
  { label: 'できること', href: '/#features' },
  { label: '使い方', href: '/guide', section: 'guide' },
  { label: 'タイピング', href: '/typing', section: 'typing' },
  { label: 'ダウンロード', href: '/#install' },
  PRIVACY,
  GITHUB,
]

interface HeaderProps {
  /** トップのページ。省くと、ほかのページ用のナビになる */
  top?: boolean
  current?: Section
}

export function Header({ top = false, current }: HeaderProps) {
  return (
    <header className={styles.header}>
      <div className={styles.inner}>
        <a href={top ? '#top' : '/'} aria-label="KinaMoci トップへ" className={styles.brand}>
          <Logo />
          <span className={styles.name}>KinaMoci</span>
        </a>
        <nav aria-label="メイン" className={styles.nav}>
          {(top ? TOP_ITEMS : PAGE_ITEMS).map(({ label, href, section }) => (
            <a key={label} href={href} aria-current={section && section === current ? 'page' : undefined}>
              {label}
            </a>
          ))}
        </nav>
        <ThemeSwitch />
      </div>
    </header>
  )
}
