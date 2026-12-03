<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import { X } from '@lucide/vue'
import { DialogClose, DialogContent, DialogOverlay, DialogPortal } from 'reka-ui'
import { cn } from '@/lib/utils'

const props = withDefaults(
  defineProps<{
    side?: 'right' | 'left' | 'bottom'
    class?: HTMLAttributes['class']
  }>(),
  { side: 'right' },
)

const sideClasses = {
  right: 'inset-y-0 right-0 h-full w-full sm:max-w-lg border-l',
  left: 'inset-y-0 left-0 h-full w-full sm:max-w-md border-r',
  bottom: 'inset-x-0 bottom-0 max-h-[85vh] rounded-t-2xl border-t',
}
</script>

<template>
  <DialogPortal>
    <DialogOverlay class="fixed inset-0 z-50 bg-ctp-crust/70 backdrop-blur-xs" />
    <DialogContent
      :class="
        cn(
          'fixed z-50 flex flex-col border-border bg-card text-card-foreground shadow-2xl outline-none',
          sideClasses[side],
          props.class,
        )
      "
    >
      <slot />
      <DialogClose
        class="absolute right-3.5 top-3.5 rounded-md p-1 text-muted-foreground transition-colors hover:bg-accent hover:text-foreground cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-ring"
      >
        <X class="size-4" />
        <span class="sr-only">Close</span>
      </DialogClose>
    </DialogContent>
  </DialogPortal>
</template>
