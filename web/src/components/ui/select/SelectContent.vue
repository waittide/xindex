<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import { SelectContent, SelectPortal, SelectViewport } from 'reka-ui'
import { cn } from '@/lib/utils'

const props = withDefaults(
  defineProps<{
    class?: HTMLAttributes['class']
    position?: 'item-aligned' | 'popper'
    sideOffset?: number
  }>(),
  {
    position: 'popper',
    sideOffset: 4,
  },
)
</script>

<template>
  <SelectPortal>
    <SelectContent
      :position="position"
      :side-offset="sideOffset"
      :class="
        cn(
          'z-50 max-h-72 min-w-32 overflow-hidden rounded-lg border border-border bg-popover text-popover-foreground shadow-lg data-[state=open]:animate-in data-[state=closed]:animate-out data-[state=closed]:fade-out-0 data-[state=open]:fade-in-0 data-[state=closed]:zoom-out-95 data-[state=open]:zoom-in-95',
          position === 'popper' && 'w-(--reka-select-trigger-width)',
          props.class,
        )
      "
    >
      <SelectViewport class="p-1 max-h-72 overflow-y-auto">
        <slot />
      </SelectViewport>
    </SelectContent>
  </SelectPortal>
</template>
