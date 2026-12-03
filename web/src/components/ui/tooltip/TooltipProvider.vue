<script setup lang="ts">
import { TooltipProvider } from 'reka-ui'
defineProps<{ delayDuration?: number }>()
</script>
<template>
  <TooltipProvider :delay-duration="delayDuration ?? 180">
    <slot />
  </TooltipProvider>
</template>
