import { cva, type VariantProps } from 'class-variance-authority'

export { default as Badge } from './Badge.vue'

export const badgeVariants = cva(
  'inline-flex items-center justify-center rounded-md border px-2 py-0.5 text-xs font-medium w-fit whitespace-nowrap shrink-0 [&>svg]:size-3 gap-1 transition-colors',
  {
    variants: {
      variant: {
        default: 'border-transparent bg-primary text-primary-foreground',
        secondary: 'border-transparent bg-secondary text-secondary-foreground',
        destructive: 'border-destructive/30 bg-destructive/15 text-destructive',
        outline: 'border-border text-foreground bg-transparent',
        success: 'border-ctp-green/30 bg-ctp-green/15 text-ctp-green',
        warning: 'border-ctp-yellow/35 bg-ctp-yellow/15 text-ctp-yellow',
        info: 'border-ctp-blue/30 bg-ctp-blue/15 text-ctp-blue',
        peach: 'border-ctp-peach/30 bg-ctp-peach/15 text-ctp-peach',
        mauve: 'border-ctp-mauve/30 bg-ctp-mauve/15 text-ctp-mauve',
      },
    },
    defaultVariants: {
      variant: 'default',
    },
  },
)

export type BadgeVariants = VariantProps<typeof badgeVariants>
