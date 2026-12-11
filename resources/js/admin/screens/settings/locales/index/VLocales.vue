<!-- `v-locales`, ported from resources/views/admin/settings/locales/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'
import VMediaImages from '../../../../components/internal/media/images/VMediaImages.vue'

export default defineComponent({
    name: 'VLocales',
    components: { VMediaImages },

    data() {
        return {
            locale: {
                image: [],
            },

            isLoading: false,

            selectedLocales: 0,
        }
    },

    computed: {
        /**
         * The number of columns the datagrid's rows are laid out in.
         */
        gridsCount() {
            let count = this.$refs.datagrid.available.columns.length;

            if (this.$refs.datagrid.available.actions.length) {
                ++count;
            }

            if (this.$refs.datagrid.available.massActions.length) {
                ++count;
            }

            return count;
        },
    },

    methods: {
        /**
         * Create the locale, or update it when the form holds an id.
         */
        updateOrCreate(params, { resetForm, setErrors  }) {
            this.isLoading = true;

            let formData = new FormData(this.$refs.createLocaleForm);

            if (params.id) {
                formData.append('_method', 'put');
            }

            this.$axios.post(params.id ? `${$route('admin.settings.locales.update')}` : `${$route('admin.settings.locales.store')}`, formData, {
                headers: {
                    'Content-Type': 'multipart/form-data'
                }
            })
            .then((response) => {
                this.isLoading = false;

                this.$refs.localeUpdateOrCreateModal.close();

                this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                this.$refs.datagrid.get();

                resetForm();
            })
            .catch(error => {
                this.isLoading = false;

                if (error.response.status == 422) {
                    setErrors(error.response.data.errors);
                }
            });
        },

        /**
         * Fetch the locale and open the modal on it.
         */
        editModal(url) {
            this.$axios.get(url)
                .then((response) => {
                    this.locale = {
                        ...response.data.data,
                            image: response.data.data.logo_path
                            ? [{ id: 'logo_url', url: response.data.data.logo_url }]
                            : [],
                    };

                    this.$refs.localeUpdateOrCreateModal.toggle();
                })
        },

        /**
         * Empty the locale the modal is bound to.
         */
        resetForm() {
            this.locale = {
                image: [],
            };
        }
    },
})
</script>

<template>
                <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                    <p class="text-xl font-bold text-gray-800 dark:text-white">
                        {{ $t('admin::app.settings.locales.index.title') }}
    </p>

                    <div class="flex items-center gap-x-2.5">
                        <!-- Locale Create Button -->
                        <template v-if="$can('settings.locales.create')">
    <button
                                type="button"
                                class="primary-button"
                                @click="selectedLocales=0;resetForm();$refs.localeUpdateOrCreateModal.toggle()"
                            >
                                {{ $t('admin::app.settings.locales.index.create-btn') }}
    </button>
                        </template>
    </div>
                </div>

                <DataTable :src="$route('admin.settings.locales.index')" ref="datagrid" :shimmer-columns="5">
                    <!-- DataGrid Body -->
                    <template #body="{
                        isLoading,
                        available,
                        applied,
                        selectAll,
                        sort,
                        performAction
                    }">
                        <template v-if="isLoading">
                            <Shimmer name="datagrid.table.body" :columns="5" />
    </template>

                        <template v-else>
                            <div
                                v-for="record in available.records"
                                class="row grid items-center gap-2.5 border-b px-4 py-4 text-gray-600 transition-all hover:bg-gray-50 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950"
                                :style="`grid-template-columns: repeat(${gridsCount}, minmax(0, 1fr))`"
                            >
                                <!-- ID -->
                                <p>{{ record.id }}</p>

                                <!-- Code -->
                                <p>{{ record.code }}</p>

                                <!-- Name -->
                                <p>{{ record.name }}</p>

                                <!-- Direction -->
                                <p>{{ record.direction }}</p>

                                <!-- Actions -->
                                <div class="flex justify-end">
                                    <template v-if="$can('settings.locales.edit')">
    <a @click="selectedLocales=1; editModal(record.actions.find(action => action.index === 'edit')?.url)">
                                            <span
                                                :class="record.actions.find(action => action.index === 'edit')?.icon"
                                                class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                            >
                                            </span>
                                        </a>
                                    </template>
                                    <template v-if="$can('settings.locales.delete')">
    <a @click="performAction(record.actions.find(action => action.index === 'delete'))">
                                            <span
                                                :class="record.actions.find(action => action.index === 'delete')?.icon"
                                                class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                            >
                                            </span>
                                        </a>
                                    </template>
    </div>
                            </div>
                        </template>
                    </template>
                </DataTable>
                <AdminForm v-slot="{ meta, errors, handleSubmit, setFieldError }" as="div" ref="modalForm">
                    <form
                        @submit="handleSubmit($event, updateOrCreate)"
                        ref="createLocaleForm"
                    >

                        <Dialog ref="localeUpdateOrCreateModal"><template #header>
                                <p class="text-lg font-bold text-gray-800 dark:text-white">
                                    <span v-if="selectedLocales">
                                        {{ $t('admin::app.settings.locales.index.edit.title') }}
    </span>

                                    <span v-else>
                                        {{ $t('admin::app.settings.locales.index.create.title') }}
    </span>
                                </p>
                            </template><template #content>

                                <FormControl type="hidden" name="id" v-model="locale.id" />
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.settings.locales.index.create.code') }}
    </FormLabel>
                                    <FormControl type="text" id="code" name="code" rules="required" v-model="locale.code" :label="$t('admin::app.settings.locales.index.create.code')" :placeholder="$t('admin::app.settings.locales.index.create.code')" :disabled="locale.id" />
                                    <FormError control-name="code" />
    </FormField>
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.settings.locales.index.create.name') }}
    </FormLabel>
                                    <FormControl type="text" id="name" name="name" rules="required" v-model="locale.name" :label="$t('admin::app.settings.locales.index.create.name')" :placeholder="$t('admin::app.settings.locales.index.create.name')" />
                                    <FormError control-name="name" />
    </FormField>
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.settings.locales.index.create.direction') }}
    </FormLabel>
                                    <FormControl type="select" id="direction" name="direction" rules="required" v-model="locale.direction" :label="$t('admin::app.settings.locales.index.create.direction')">
                                        <!-- Default Option -->
                                        <option value="">
                                            {{ $t('admin::app.settings.locales.index.create.select-direction') }}
    </option>

                                        <option
                                            value="ltr"
                                            selected
                                            title="Text direction left to right"
                                        >
                                            {{ $t('admin::app.settings.locales.index.datagrid.ltr') }}
    </option>

                                        <option
                                            value="rtl"
                                            title="Text direction right to left"
                                        >
                                            {{ $t('admin::app.settings.locales.index.datagrid.rtl') }}
    </option>
                                    </FormControl>
                                    <FormError control-name="direction" />
    </FormField>
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.settings.locales.index.create.locale-logo') }}
    </FormLabel>
                                    <div class="hidden">
                                        <MediaImages name="logo_path" accepted-types=".jpeg,.jpg,.png,.svg,.webp" :uploaded-images="locale.image" />
    </div>

                                    <v-media-images
                                        name="logo_path"
                                        accepted-types=".jpeg,.jpg,.png,.svg,.webp"
                                        :uploaded-images='locale.image'
                                        :errors="errors"
                                        :set-field-error="setFieldError"
                                    >
                                    </v-media-images>

                                    <FormError control-name="logo_path" />
    </FormField>
                                <p class="text-xs text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.settings.locales.index.logo-size') }}
    </p>

                            </template><template #footer>
                                <!-- Save Button -->
                                <Button button-type="button" class="primary-button" :title="$t('admin::app.settings.locales.index.create.save-btn')" :loading="isLoading" :disabled="isLoading" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>

                    </form>
                </AdminForm>        
</template>
