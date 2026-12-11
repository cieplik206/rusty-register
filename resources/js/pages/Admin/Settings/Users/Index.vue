<!-- Ported from resources/views/admin/settings/users/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VUsers from '../../../../admin/screens/settings/users/index/VUsers.vue'
</script>

<template>
    <Head :title="$t('admin::app.settings.users.index.title')" />

        <v-users />
</template>
