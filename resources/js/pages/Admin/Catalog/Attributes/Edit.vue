<!-- Ported from resources/views/admin/catalog/attributes/edit.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VEditAttributes from '../../../../admin/screens/catalog/attributes/edit/VEditAttributes.vue'
</script>

<template>
    <Head :title="$t('admin::app.catalog.attributes.edit.title')" />

        <!-- Input Form -->
        <AdminForm :action="$route('admin.catalog.attributes.update', ($translatable($page.props.attribute))?.id)" enctype="multipart/form-data" method="PUT" v-slot="{ meta, errors, setValues, setFieldError }">
            <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.catalog.attributes.edit.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.catalog.attributes.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.catalog.attributes.edit.back-btn') }}
    </a>

                    <!-- Save Button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.catalog.attributes.edit.save-btn') }}
    </button>
                </div>
            </div>

            <!-- Edit Attributes Vue Components -->
            <v-edit-attributes />
        </AdminForm>
</template>
