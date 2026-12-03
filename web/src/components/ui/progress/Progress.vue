<script setup lang="ts">
import type { HTMLAttributes } from 'vue'
import { computed } from 'vue'
import { ProgressIndicator, ProgressRoot } from 'reka-ui'
import { cn } from '@/lib/utils'

const props = withDefaults(
  defineProps<{
    modelValue?: number
    max?: number
    /** 开启黑白 -> 原色渐变（用于整理进度条） */
    colorRamp?: boolean
    class?: HTMLAttributes['class']
  }>(),
  {
    modelValue: 0,
    max: 100,
    colorRamp: false,
  },
)

const ratio = computed(() => Math.min(1, Math.max(0, (props.modelValue ?? 0) / (props.max || 100))))
const pct = computed(() => Math.round(ratio.value * 1000) / 10)
</script>

<template>
  <ProgressRoot
    :model-value="modelValue"
    :max="max"
    :class="cn('relative h-2 w-full overflow-hidden rounded-full bg-secondary', props.class)"
  >
    <ProgressIndicator
      class="h-full w-full flex-1 transition-all duration-300"
      :class="colorRamp ? 'bg-gradient-to-r from-ctp-blue via-primary to-ctp-green' : 'bg-primary'"
      :style="{
        transform: `translateX(-${100 - pct}%)`,
        filter: colorRamp ? `grayscale(${Math.round((1 - ratio) * 100)}%)` : undefined,
      }"
    />
  </ProgressRoot>
</template>
