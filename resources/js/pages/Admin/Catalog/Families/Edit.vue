<!-- Ported from resources/views/admin/catalog/families/edit.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VFamilyAttributes from '../../../../admin/screens/catalog/families/edit/VFamilyAttributes.vue'
</script>

<template>
    <Head :title="$t('admin::app.catalog.families.edit.title')" />

        <!-- Input Form -->
        <AdminForm method="PUT" :action="$route('admin.catalog.families.update', $page.props.attributeFamily?.id)" v-slot="{ meta, errors, setValues, setFieldError }">

            <!-- Page Header -->
            <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.catalog.families.edit.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <a
                        :href="$route('admin.catalog.families.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.catalog.families.edit.back-btn') }}
    </a>

                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.catalog.families.edit.save-btn') }}
    </button>
                </div>
            </div>

            <!-- Container -->
            <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                <!-- Left Container -->

                <div class="box-shadow flex flex-1 flex-col gap-2 rounded-sm bg-white dark:bg-gray-900 max-xl:flex-auto">
                    <v-family-attributes />
                </div>

                <!-- Right Container -->
                <div class="flex w-90 max-w-full select-none flex-col gap-2">
                    <!-- General Panel -->
                    <Accordion><template #header>
                            <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.catalog.families.edit.general') }}
    </p>
                        </template><template #content>
                            <FormField>
                                <FormLabel class="text-gray-800! dark:text-white!">
                                    {{ $t('admin::app.catalog.families.edit.code') }}
    </FormLabel>
                                <FormControl type="text" name="code" rules="required" :value="($old('code') ?? $page.props.attributeFamily?.code)" disabled="disabled" :label="$t('admin::app.catalog.families.create.code')" :placeholder="$t('admin::app.catalog.families.edit.enter-code')" />
                                <input
                                    type="hidden"
                                    name="code"
                                    :value="$page.props.attributeFamily?.code"
                                />

                                <FormError control-name="code" />
    </FormField>
                            <!-- Name -->
                            <FormField class="mb-0!">
                                <FormLabel class="text-gray-800! dark:text-white!">
                                    {{ $t('admin::app.catalog.families.edit.name') }}
    </FormLabel>
                                <FormControl type="text" name="name" rules="required" :value="($old('name') ?? $page.props.attributeFamily?.name)" :label="$t('admin::app.catalog.families.create.name')" :placeholder="$t('admin::app.catalog.families.edit.enter-name')" />
                                <FormError control-name="name" />
    </FormField>
    </template>
                        <!-- Panel Header -->

                        <!-- Panel Content -->

                    </Accordion>
    </div>

            </div>

        </AdminForm>
</template>
