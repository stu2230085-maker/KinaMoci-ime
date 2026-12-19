import { motion } from 'motion/react'
import type { ReactNode } from 'react'
import styles from './Button.module.css'
import { usePress } from './usePress'

/** 見た目ごとの、下に見えている厚み(px) */
const DEPTH = { primary: 4, flat: 0, plain: 0, outline: 0 }

interface ButtonProps {
  children: ReactNode
  look: keyof typeof DEPTH
  className?: string | undefined
}

export function LinkButton({ children, look, className = '', href }: ButtonProps & { href: string }) {
  return (
    <motion.a href={href} className={`${styles.button} ${styles[look]} ${className}`} {...usePress('button', DEPTH[look])}>
      {children}
    </motion.a>
  )
}

interface ActionButtonProps extends ButtonProps {
  onClick: () => void
  'aria-expanded'?: boolean
  'aria-controls'?: string
}

export function ActionButton({ children, look, className = '', ...rest }: ActionButtonProps) {
  return (
    <motion.button
      type="button"
      className={`${styles.button} ${styles[look]} ${className}`}
      {...rest}
      {...usePress('button', DEPTH[look])}
    >
      {children}
    </motion.button>
  )
}
