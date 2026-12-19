import { useReducedMotion } from 'motion/react'
import { press } from '../motion.config'

/**
 * 乗せると少し浮き、押すと少し沈む動き。motion の要素に渡す。
 * depth は、下に見えている厚み(px)。動いても下の端が動かないように、厚みも一緒に変える(CSS では --depth で使う)
 */
export function usePress(kind: 'button' | 'card', depth = 0) {
  const reduced = useReducedMotion()
  const style = { '--depth': `${depth}px` } as Record<string, string>
  if (reduced) return { style }

  const at = (y: number) => ({ y, '--depth': `${Math.max(0, depth - y)}px` })
  const { hover, tap } = press[kind]
  return {
    style,
    whileHover: depth > 0 ? at(hover) : { y: hover },
    whileTap: depth > 0 ? at(tap) : { y: tap },
    transition: press.spring,
    // カードの中のボタンを押したときに、カードまで沈まないようにする
    propagate: { tap: false },
  }
}
