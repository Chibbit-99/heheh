import { forwardRef, type ButtonHTMLAttributes } from 'react'
import { cx } from '../cx'

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'primary' | 'secondary' | 'ghost'
  /** 28, 32 or 40 px high, as theme.html's `.mini`, `.bt` and `.add`. */
  size?: 'sm' | 'md' | 'lg'
}

const variants = {
  primary: 'bg-text text-surface hover:opacity-85',
  secondary: 'bg-surface text-text shadow-1 hover:bg-surface-hover',
  ghost: 'text-text-muted hover:bg-surface-hover hover:text-text'
} as const

const sizes = {
  sm: 'h-7 gap-1.5 px-2.5 text-xs',
  md: 'h-8 gap-2 px-3 text-sm',
  lg: 'h-10 gap-2 px-5 text-sm'
} as const

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { variant = 'secondary', size = 'md', className, type = 'button', ...rest },
  ref
) {
  return (
    <button
      ref={ref}
      type={type}
      className={cx(
        'sc-no-drag inline-flex shrink-0 items-center justify-center rounded-md font-medium whitespace-nowrap transition-[background-color,color,opacity,scale] active:scale-[0.98]',
        'focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring',
        'disabled:pointer-events-none disabled:opacity-50',
        sizes[size],
        variants[variant],
        className
      )}
      {...rest}
    />
  )
})
