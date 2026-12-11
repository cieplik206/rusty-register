<!-- A Blade component whose wrapper only passed its attributes on: `VStarRating`. -->
<script setup lang="ts">
import { ref } from 'vue'

import VStarRating from '../internal/star-rating/VStarRating.vue'
import { forwardExpose } from './attrs'

const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VStarRating ref="inner">
        <template v-for="(_, name) in $slots" #[name]="slotProps">
            <slot :name="name" v-bind="slotProps ?? {}" />
        </template>
    </VStarRating>
</template>
