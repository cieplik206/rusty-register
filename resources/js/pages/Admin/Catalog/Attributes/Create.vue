<!-- Ported from resources/views/admin/catalog/attributes/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCreateAttributes from '../../../../admin/screens/catalog/attributes/create/VCreateAttributes.vue'
</script>

<template>
    <Head :title="$t('admin::app.catalog.attributes.create.title')" />

        <!-- Input Form -->
        <AdminForm :action="$route('admin.catalog.attributes.store')" enctype="multipart/form-data" v-slot="{ meta, errors, setValues, setFieldError }">

            <!-- Actions Buttons -->
            <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.catalog.attributes.create.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.catalog.attributes.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.catalog.attributes.create.back-btn') }}
    </a>

                    <!-- Save Button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.catalog.attributes.create.save-btn') }}
    </button>
                </div>
            </div>

            <!-- Create Attributes Vue Components -->
            <v-create-attributes />

        </AdminForm>
</template>
