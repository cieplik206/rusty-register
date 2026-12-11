<!-- `v-currencies`, ported from resources/views/admin/settings/currencies/index.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCurrencies',
    data() {
        return {
            isEditable: 0,

            isLoading: false,

            selectedCurrency: {},

            positions: ($props().currencyPositions),
        };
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

            let formData = new FormData(this.$refs.currencyCreateForm);

            if (params.id) {
                formData.append('_method', 'put');
            }

            this.$axios.post(params.id ? `${$route('admin.settings.currencies.update')}` : `${$route('admin.settings.currencies.store')}`, formData)
                .then((response) => {
                    this.isLoading = false;

                    this.$refs.currencyUpdateOrCreateModal.close();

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

        editModal(url) {
            this.isEditable = 1;

            this.$axios.get(url)
                .then((response) => {
                    this.selectedCurrency = response.data;

                    this.$refs.currencyUpdateOrCreateModal.toggle();
                })
                .catch(error => {
                    this.$emitter.emit('add-flash', { type: 'error', message: error.response.data.message });
                });
        },
    }
})
</script>

<template>
                <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                    <p class="text-xl font-bold text-gray-800 dark:text-white">
                        {{ $t('admin::app.settings.currencies.index.title') }}
    </p>

                    <div class="flex items-center gap-x-2.5">
                        <!-- Create Currency Button -->
                        <template v-if="$can('settings.currencies.create')">
    <button
                                type="button"
                                class="primary-button"
                                @click="isEditable=0; selectedCurrency={}; $refs.currencyUpdateOrCreateModal.toggle();"
                            >
                                {{ $t('admin::app.settings.currencies.index.create-btn') }}
    </button>
                        </template>
    </div>
                </div>

                <DataTable :src="$route('admin.settings.currencies.index')" ref="datagrid" :shimmer-columns="4">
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
                                <!-- Currency ID -->
                                <p>{{ record.id }}</p>

                                <!-- Currency Name -->
                                <p>{{ record.name }}</p>

                                <!-- Currency Code -->
                                <p>{{ record.code }}</p>

                                <!-- Actions -->
                                <div class="flex justify-end">
                                    <template v-if="$can('settings.currencies.edit')">
    <a @click="selectedCurrencies=1; editModal(record.actions.find(action => action.index === 'edit')?.url)">
                                            <span
                                                :class="record.actions.find(action => action.index === 'edit')?.icon"
                                                class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                            >
                                            </span>
                                        </a>
                                    </template>
                                    <template v-if="$can('settings.currencies.delete')">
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
                <!-- Modal Form -->
                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div" ref="modalForm">
                    <form
                        @submit="handleSubmit($event, updateOrCreate)"
                        ref="currencyCreateForm"
                    >
                        <Dialog ref="currencyUpdateOrCreateModal"><template #header>
                                <p
                                    class="text-lg font-bold text-gray-800 dark:text-white"
                                    v-if="isEditable"
                                >
                                    {{ $t('admin::app.settings.currencies.index.edit.title') }}
    </p>

                                <p
                                    class="text-lg font-bold text-gray-800 dark:text-white"
                                    v-else
                                >
                                    {{ $t('admin::app.settings.currencies.index.create.title') }}
    </p>
                            </template><template #content>

                                <FormControl type="hidden" name="id" v-model="selectedCurrency.id" />
                                <!-- Code -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.settings.currencies.index.create.code') }}
    </FormLabel>
                                    <FormControl type="text" name="code" rules="required|min:3|max:3" :value="selectedCurrency.code" :label="$t('admin::app.settings.currencies.index.create.code')" :placeholder="$t('admin::app.settings.currencies.index.create.code')" :disabled="selectedCurrency.code" />
                                    <FormError control-name="code" />
    </FormField>
                                <!-- Name -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.settings.currencies.index.create.name') }}
    </FormLabel>
                                    <FormControl type="text" name="name" rules="required" :value="$old('name')" v-model="selectedCurrency.name" :label="$t('admin::app.settings.currencies.index.create.name')" :placeholder="$t('admin::app.settings.currencies.index.create.name')" />
                                    <FormError control-name="name" />
    </FormField>
                                <!-- Symbol -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.settings.currencies.index.create.symbol') }}
    </FormLabel>
                                    <FormControl type="text" name="symbol" :value="$old('symbol')" v-model="selectedCurrency.symbol" :label="$t('admin::app.settings.currencies.index.create.symbol')" :placeholder="$t('admin::app.settings.currencies.index.create.symbol')" />
                                    <FormError control-name="symbol" />
    </FormField>
                                <!-- Decimal -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.settings.currencies.index.create.decimal') }}
    </FormLabel>
                                    <FormControl type="text" name="decimal" :value="$old('decimal')" rules="numeric|between:0,9" v-model="selectedCurrency.decimal" :label="$t('admin::app.settings.currencies.index.create.decimal')" :placeholder="$t('admin::app.settings.currencies.index.create.decimal')" />
                                    <FormError control-name="decimal" />
    </FormField>
                                <!-- Group Separator -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.settings.currencies.index.create.group-separator') }}
    </FormLabel>
                                    <FormControl type="text" name="group_separator" :value="$old('group_separator')" :rules="{ regex: /^[,\.' ]$/ }" v-model="selectedCurrency.group_separator" :label="$t('admin::app.settings.currencies.index.create.group-separator')" :placeholder="$t('admin::app.settings.currencies.index.create.group-separator')" />
                                    <p class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.settings.currencies.index.create.group-separator-note', { 'attribute': $t('admin::app.settings.currencies.index.create.group-separator') }) }}
    </p>

                                    <FormError control-name="group_separator" />
    </FormField>
                                <!-- Decimal Separator -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.settings.currencies.index.create.decimal-separator') }}
    </FormLabel>
                                    <FormControl type="text" name="decimal_separator" :value="$old('decimal_separator')" :rules="{ regex: /^[,\.]+$/ }" v-model="selectedCurrency.decimal_separator" :label="$t('admin::app.settings.currencies.index.create.decimal-separator')" :placeholder="$t('admin::app.settings.currencies.index.create.decimal-separator')" />
                                    <p class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.settings.currencies.index.create.decimal-separator-note', { 'attribute': $t('admin::app.settings.currencies.index.create.decimal-separator') }) }}
    </p>

                                    <FormError control-name="decimal_separator" />
    </FormField>
                                <!-- Currency Position -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.settings.currencies.index.create.currency-position') }}
    </FormLabel>
                                    <FormControl type="select" name="currency_position" v-model="selectedCurrency.currency_position" :label="$t('admin::app.settings.currencies.index.create.currency-position')">
                                        <option value="">{{ $t('admin::app.settings.taxes.categories.index.create.select') }}</option>

                                        <option
                                            v-for="(position, key) in positions"
                                            :value="key"
                                            :text="position"
                                            :selected="key == selectedCurrency.currency_position"
                                        >
                                        </option>
                                    </FormControl>
                                    <FormError control-name="currency_position" />
    </FormField>

                            </template><template #footer>
                                <!-- Save Button -->
                                <Button button-type="button" class="primary-button" :title="$t('admin::app.settings.currencies.index.create.save-btn')" :loading="isLoading" :disabled="isLoading" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>
    </form>
                </AdminForm>        
</template>
