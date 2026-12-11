<!-- A Blade component whose wrapper only passed its attributes on: `VMultiselect`. -->
<script setup lang="ts">
import { ref } from 'vue'

import VMultiselect from '../internal/form/control-group/advance/multiselect/VMultiselect.vue'
import { forwardExpose } from './attrs'

const inner = ref()
defineOptions({ inheritAttrs: false })
defineExpose(forwardExpose(inner))
</script>

<template>
    <VMultiselect ref="inner" v-bind="($attrs as { name: string })">
        <template v-for="(_, name) in $slots" #[name]="slotProps">
            <slot :name="name" v-bind="slotProps ?? {}" />
        </template>
    </VMultiselect>
</template>
