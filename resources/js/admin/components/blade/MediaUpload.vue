<!-- A Blade component whose wrapper only passed its attributes on: `VMediaUpload`. -->
<script setup lang="ts">
import { ref } from 'vue'

import VMediaUpload from '../internal/media/upload/VMediaUpload.vue'
import { forwardExpose } from './attrs'

const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VMediaUpload ref="inner">
        <template v-for="(_, name) in $slots" #[name]="slotProps">
            <slot :name="name" v-bind="slotProps ?? {}" />
        </template>
    </VMediaUpload>
</template>
