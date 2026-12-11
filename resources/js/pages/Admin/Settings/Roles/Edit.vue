<!-- Ported from resources/views/admin/settings/roles/edit.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VAccessControl from '../../../../admin/screens/settings/roles/edit/VAccessControl.vue'
</script>

<template>
    <Head :title="$t('admin::app.settings.roles.edit.title')" />

        <!-- Page Title -->

        <AdminForm method="PUT" :action="$route('admin.settings.roles.update', $page.props.role?.id)" v-slot="{ meta, errors, setValues, setFieldError }">

            <div class="flex items-center justify-between">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.settings.roles.edit.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.settings.roles.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.settings.roles.edit.back-btn') }}
    </a>

                    <!-- Save Button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.settings.roles.edit.save-btn') }}
    </button>
                </div>
            </div>

            <!-- body content -->
            <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                <!-- Left sub-component -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                    <!-- Access Control Input Fields -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.settings.roles.edit.access-control') }}
    </p>

                        <!-- Edit Role for  -->
                        <v-access-control />
                    </div>

                </div>

                <!-- Right sub-component -->
                <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">

                    <Accordion><template #header>
                            <div class="flex items-center justify-between">
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.settings.roles.edit.general') }}
    </p>
                            </div>
                        </template><template #content>
                            <!-- Name -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.roles.edit.name') }}
    </FormLabel>
                                <FormControl type="text" id="name" name="name" rules="required" :value="($truthy($old('name')) ? $old('name') : $page.props.role?.name)" :label="$t('admin::app.settings.roles.edit.name')" :placeholder="$t('admin::app.settings.roles.edit.name')" />
                                <FormError control-name="name" />
    </FormField>
                            <!-- Description -->
                            <FormField class="mb-0!">
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.roles.edit.description') }}
    </FormLabel>
                                <FormControl type="textarea" id="description" name="description" rules="required" :value="($truthy($old('description')) ? $old('description') : $page.props.role?.description)" :label="$t('admin::app.settings.roles.edit.description')" :placeholder="$t('admin::app.settings.roles.edit.description')" />
                                <FormError control-name="description" />
    </FormField>
    </template>

                    </Accordion>

                </div>
            </div>

        </AdminForm>
</template>
