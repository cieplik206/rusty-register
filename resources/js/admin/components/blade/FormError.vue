<!-- `admin::form.control-group.error`: the field's validation message, announced politely. -->
<script setup lang="ts">
import { ERROR_CLASS } from '../ui/variants'

defineOptions({ inheritAttrs: false })
const props = withDefaults(defineProps<{ name?: string | null; controlName?: string }>(), { name: null, controlName: '' })
</script>

<template>
    <v-error-message v-slot="{ message }" v-bind="$attrs" :name="props.name ?? props.controlName">
        <p v-bind="$attrs" :class="ERROR_CLASS" data-field-error role="alert" v-text="message"></p>
    </v-error-message>
</template>
