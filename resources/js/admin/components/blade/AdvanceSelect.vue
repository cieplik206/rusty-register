<!-- A Blade component whose wrapper only passed its attributes on: `VSelect`. -->
<script setup lang="ts">
import { ref } from 'vue'

import VSelect from '../internal/form/control-group/advance/select/VSelect.vue'
import { forwardExpose } from './attrs'

const inner = ref()
defineOptions({ inheritAttrs: false })
defineExpose(forwardExpose(inner))
</script>

<template>
    <VSelect ref="inner" v-bind="($attrs as { name: string })">
        <template v-for="(_, name) in $slots" #[name]="slotProps">
            <slot :name="name" v-bind="slotProps ?? {}" />
        </template>
    </VSelect>
</template>
