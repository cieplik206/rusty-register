<!-- `admin::form.control-group.label`. -->
<script setup lang="ts">
import { LABEL_CLASS } from '../ui/variants'
</script>

<template>
    <label :class="LABEL_CLASS"><slot /></label>
</template>
