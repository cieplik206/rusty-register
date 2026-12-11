<!-- `Badge`: a short status label in one of the theme's tones. -->
<script setup lang="ts">
import { BADGE_BASE, BADGE_CLASS, type Tone } from './variants'

withDefaults(defineProps<{ tone?: Tone }>(), { tone: 'neutral' })
</script>

<template>
    <span :class="[BADGE_BASE, BADGE_CLASS[tone]]"><slot /></span>
</template>
