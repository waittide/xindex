<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import { AlertDialogAction } from 'reka-ui'
import { cn } from '@/lib/utils'
import { buttonVariants, type ButtonVariants } from '../button'

const props = withDefaults(
  defineProps<{
    variant?: ButtonVariants['variant']
    class?: HTMLAttributes['class']
  }>(),
  { variant: 'destructive' },
)
</script>
<template>
  <AlertDialogAction :class="cn(buttonVariants({ variant }), props.class)">
    <slot />
  </AlertDialogAction>
</template>
