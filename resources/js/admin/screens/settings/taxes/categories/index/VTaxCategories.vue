<!-- `v-tax-categories`, ported from resources/views/admin/settings/taxes/categories/index.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VTaxCategories',
    data() {
        return {
            taxRates: ($props().taxRates),

            selectedTaxRates: {},

            selectedTaxCategories: 0,

            isLoading: false,
        }
    },

    computed: {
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
        updateOrCreate(params, { resetForm, setErrors }) {
            this.isLoading = true;

            let formData = new FormData(this.$refs.taxCategoryCreateForm);

            if (params.id) {
                formData.append('_method', 'put');
            }

            this.$axios.post(params.id ? `${$route('admin.settings.taxes.categories.update')}` : `${$route('admin.settings.taxes.categories.store')}`, formData,{
                headers: {
                    'Content-Type': 'multipart/form-data'
                    }
                })
                .then((response) => {
                    this.isLoading = false;

                    this.$refs.taxCategory.toggle();

                    this.$refs.datagrid.get();

                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    this.selectedTaxRates = {};
                })
                .catch((error) => {
                    this.isLoading = false;
                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });
        },

        editModal(url) {
            this.$axios.get(url)
                .then(response => {
                    this.selectedTaxRates = response.data.data;

                    this.$refs.taxCategory.toggle();
                })
                .catch(error => this.$emitter.emit('add-flash', {
                    type: 'error', message: error.response.data.message
                }));
        },
    },
})
</script>

<template>
                <div class="flex items-center justify-between">
                    <p class="text-xl font-bold text-gray-800 dark:text-white">
                        {{ $t('admin::app.settings.taxes.categories.index.title') }}
    </p>

                    <div class="flex items-center gap-x-2.5">
                        <div class="flex items-center gap-x-2.5">
                            <!-- Create Tax Category Button -->
                            <template v-if="$can('settings.taxes.tax_categories.create')">
    <button
                                    type="button"
                                    class="primary-button"
                                    @click="selectedTaxRates={}; selectedTaxCategories=0; $refs.taxCategory.toggle()"
                                >
                                    {{ $t('admin::app.settings.taxes.categories.index.create.title') }}
    </button>
                            </template>
    </div>
                    </div>
                </div>

                <DataTable :src="$route('admin.settings.taxes.categories.index')" ref="datagrid" :shimmer-columns="4">
                    <template #body="{
                        isLoading,
                        available,
                        applied,
                        selectAll,
                        sort,
                        performAction
                    }">
                        <template v-if="isLoading">
                            <Shimmer name="datagrid.table.body" :columns="4" />
    </template>

                        <template v-else>
                            <div
                                v-for="record in available.records"
                                class="row grid items-center gap-2.5 border-b px-4 py-4 text-gray-600 transition-all hover:bg-gray-50 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950"
                                :style="`grid-template-columns: repeat(${gridsCount}, minmax(0, 1fr))`"
                            >
                                <!-- ID -->
                                <p>{{ record.id }}</p>

                                <!-- Name -->
                                <p>{{ record.name }}</p>

                                <!-- Code -->
                                <p>{{ record.code }}</p>

                                <!-- Actions -->
                                <div class="flex justify-end">
                                    <template v-if="$can('settings.taxes.tax_categories.edit')">
    <a @click="selectedTaxCategories=1; editModal(record.actions.find(action => action.index === 'edit')?.url)">
                                            <span
                                                :class="record.actions.find(action => action.index === 'edit')?.icon"
                                                class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                            >
                                            </span>
                                        </a>
                                    </template>
                                    <template v-if="$can('settings.taxes.tax_categories.delete')">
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
                <!-- Model Form -->
                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div" ref="modalForm">
                    <form
                        @submit="handleSubmit($event, updateOrCreate)"
                        ref="taxCategoryCreateForm"
                    >
                        <Dialog ref="taxCategory"><template #header>
                                <p class="text-lg font-bold text-gray-800 dark:text-white">
                                    <span v-if="selectedTaxCategories">
                                        {{ $t('admin::app.settings.taxes.categories.index.edit.title') }}
    </span>

                                    <span v-else>
                                        {{ $t('admin::app.settings.taxes.categories.index.create.title') }}
    </span>
                                </p>
                            </template><template #content>
                                <!-- Code -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.settings.taxes.categories.index.create.code') }}
    </FormLabel>
                                    <FormControl type="hidden" name="id" v-model="selectedTaxRates.id" />
                                    <FormControl type="text" id="code" name="code" rules="required" v-model="selectedTaxRates.code" :label="$t('admin::app.settings.taxes.categories.index.create.code')" :placeholder="$t('admin::app.settings.taxes.categories.index.create.code')" />
                                    <FormError control-name="code" />
    </FormField>
                                <!-- Name -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.settings.taxes.categories.index.create.name') }}
    </FormLabel>
                                    <FormControl type="text" id="name" name="name" rules="required" v-model="selectedTaxRates.name" :label="$t('admin::app.settings.taxes.categories.index.create.name')" :placeholder="$t('admin::app.settings.taxes.categories.index.create.name')" />
                                    <FormError control-name="name" />
    </FormField>
                                <!-- Description -->
                                <FormField class="mb-0!">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.settings.taxes.categories.index.create.description') }}
    </FormLabel>
                                    <FormControl type="textarea" id="description" name="description" rules="required" v-model="selectedTaxRates.description" :label="$t('admin::app.settings.taxes.categories.index.create.description')" :placeholder="$t('admin::app.settings.taxes.categories.index.create.description')" />
                                    <FormError control-name="description" />
    </FormField>
                                <!-- Select Tax Rates -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.settings.taxes.categories.index.create.tax-rates') }}
    </FormLabel>
                                    <!-- Tax Rates Notice -->
                                    <template v-if="! taxRates.length">
                                        <p class="mt-1.5 text-sm text-amber-600 dark:text-amber-400">
                                            {{ $t('admin::app.settings.taxes.categories.index.create.empty-text') }}
                                            <template v-if="$can('settings.taxes.tax_rates.create')">
    <a
                                                    :href="$route('admin.settings.taxes.rates.create')"
                                                    class="font-semibold underline"
                                                    target="_blank"
                                                >
                                                    {{ $t('admin::app.settings.taxes.categories.index.create.add-tax-rates') }}
    </a>
                                            </template>
    </p>
                                    </template>

                                    <template v-else>
                                        <v-field
                                            name="taxrates[]"
                                            rules="required"
                                            :label="$t('admin::app.settings.taxes.categories.index.create.tax-rates')"
                                            v-model="selectedTaxRates.tax_rates"
                                            multiple
                                        >
                                            <select
                                                name="taxrates[]"
                                                class="flex min-h-9.75 w-full rounded-md border px-3 py-2 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                                                :class="[errors['taxrates[]'] ? 'border border-red-600 hover:border-red-600' : '']"
                                                multiple
                                                v-model="selectedTaxRates.tax_rates"
                                            >
                                                <option
                                                    v-for="taxRate in taxRates"
                                                    :value="taxRate.id"
                                                    :text="taxRate.identifier"
                                                >
                                                </option>
                                            </select>
                                        </v-field>

                                        <FormError control-name="taxrates[]" />
    </template>
                                </FormField>
    </template><template #footer>
                                <!-- Save Button -->
                                <Button button-type="submit" class="primary-button" :title="$t('admin::app.settings.taxes.categories.index.create.save-btn')" :loading="isLoading" :disabled="isLoading || ! taxRates.length" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>
    </form>
                </AdminForm>        
</template>
