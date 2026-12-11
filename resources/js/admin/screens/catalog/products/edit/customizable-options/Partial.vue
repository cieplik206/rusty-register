<!-- Ported from resources/views/admin/catalog/products/edit/customizable-options.html -->
<script setup lang="ts">
import VCustomizableOptions from './VCustomizableOptions.vue'
import { computed } from 'vue'
import { usePage } from '@inertiajs/vue3'
import { useFormErrors } from 'vee-validate'

// The includer's locals (a loop's item, `with` names) over the page's props.
const props = defineProps<{ scope?: Record<string, any> }>()
const page = usePage()
const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))

const errors = useFormErrors()
import './Partial.view.js'
</script>

<template>
    <template v-if="$truthy(partialScope.product?.is_customizable)">

        <v-customizable-options :errors="errors" />

        </template>
</template>
