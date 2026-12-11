<!-- A Blade component whose wrapper only passed its attributes on: `VSeoHelper`. -->
<script setup lang="ts">
import { ref } from 'vue'

import VSeoHelper from '../internal/seo/VSeoHelper.vue'
import { forwardExpose } from './attrs'

const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VSeoHelper ref="inner">
        <template v-for="(_, name) in $slots" #[name]="slotProps">
            <slot :name="name" v-bind="slotProps ?? {}" />
        </template>
    </VSeoHelper>
</template>
