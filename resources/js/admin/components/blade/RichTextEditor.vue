<!-- A Blade component whose wrapper only passed its attributes on: `VTinymce`. -->
<script setup lang="ts">
import { ref } from 'vue'

import VTinymce from '../internal/tinymce/VTinymce.vue'
import { forwardExpose } from './attrs'

const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VTinymce ref="inner">
        <template v-for="(_, name) in $slots" #[name]="slotProps">
            <slot :name="name" v-bind="slotProps ?? {}" />
        </template>
    </VTinymce>
</template>
