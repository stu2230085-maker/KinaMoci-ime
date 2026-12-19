import { motion, useReducedMotion } from 'motion/react'
import type { ReactNode } from 'react'
import { reveal } from '../motion.config'

interface RevealProps {
  children: ReactNode
  /** 並んだブロックの何番目か。番号の分だけ、少しずつ遅れて出る */
  order?: number
  className?: string | undefined
}

/** 画面に入ったら、下からふわっと出す。一度出たら、もう動かさない */
export function Reveal({ children, order = 0, className }: RevealProps) {
  if (useReducedMotion()) return <div className={className}>{children}</div>
  return (
    <motion.div
      className={className}
      initial={{ opacity: 0, y: reveal.distance }}
      whileInView={{ opacity: 1, y: 0 }}
      viewport={{ once: true, margin: reveal.margin }}
      transition={{ ...reveal.spring, delay: order * reveal.stagger }}
    >
      {children}
    </motion.div>
  )
}
