import Lenis from 'lenis'
import { inertia } from '../motion.config'

const SCROLL_KEYS = new Set(['ArrowUp', 'ArrowDown', 'PageUp', 'PageDown', 'Home', 'End', ' '])

/** 慣性スクロールを始める。「動きを減らす」設定の間は止め、設定を変えたらその場で切り替える */
export function startInertia(): void {
  const reduced = matchMedia('(prefers-reduced-motion: reduce)')
  let lenis: Lenis | null = null

  const update = () => {
    lenis?.destroy()
    lenis = reduced.matches
      ? null
      : new Lenis({
          autoRaf: true,
          lerp: inertia.lerp,
          wheelMultiplier: inertia.wheelMultiplier,
          // 指のスクロールは、端末そのままの動きにする
          syncTouch: false,
          // ページの中で別にスクロールする場所には、かけない
          allowNestedScroll: true,
          // ページ内リンクも、同じ動きで移る
          anchors: true,
        })
  }
  update()
  reduced.addEventListener('change', update)

  // 余韻の途中でキーを押したら、余韻を捨てて、ブラウザのいつものスクロールに任せる
  window.addEventListener('keydown', ({ key }) => {
    if (!lenis?.isSmooth || !SCROLL_KEYS.has(key)) return
    lenis.stop()
    lenis.start()
  })
}
