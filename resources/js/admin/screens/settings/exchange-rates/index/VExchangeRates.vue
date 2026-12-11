<!-- `v-exchange-rates`, ported from resources/views/admin/settings/exchange-rates/index.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VExchangeRates',
    data() {
        return {
            selectedExchangeRate: {},

            selectedExchangeRates: 0,

            currencies: ($props().currencies),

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

            let formData = new FormData(this.$refs.exchangeRateCreateForm);

            if (params.id) {
                formData.append('_method', 'put');
            }

            this.$axios.post(params.id ? `${$route('admin.settings.exchange_rates.update')}` : `${$route('admin.settings.exchange_rates.store')}`, formData)
                .then((response) => {
                    this.isLoading = false;

                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    this.$refs.exchangeRateUpdateOrCreateModal.close();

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
            this.$axios.get(url)
                .then((response) => {
                    this.selectedExchangeRate = response.data.data.exchangeRate;

                    this.$refs.exchangeRateUpdateOrCreateModal.toggle();
                })
                .catch(error => this.$emitter.emit('add-flash', {
                    type: 'error', message: error.response.data.message
                }));
        },

        resetForm() {
            this.selectedExchangeRate = {};
        }
    }
})
</script>

<template>
                <div class="flex items-center justify-between">
                    <p class="text-xl font-bold text-gray-800 dark:text-white">
                        {{ $t('admin::app.settings.exchange-rates.index.title') }}
    </p>

                    <div class="flex items-center gap-x-2.5">
                        <!-- Update Exchange Rate Button -->
                        <a :href="$route('admin.settings.exchange_rates.update_rates')" class="primary-button">
                            {{ $t('admin::app.settings.exchange-rates.index.update-rates') }}
    </a>

                         <!-- Create Button -->
                        <template v-if="$can('settings.exchange_rates.create')">
    <button
                                type="button"
                                class="primary-button"
                                @click="selectedExchangeRates=0;resetForm();$refs.exchangeRateUpdateOrCreateModal.toggle()"
                            >
                                {{ $t('admin::app.settings.exchange-rates.index.create-btn') }}
    </button>
                        </template>
    </div>
                </div>

                <DataTable :src="$route('admin.settings.exchange_rates.index')" ref="datagrid" :shimmer-columns="4">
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
                                <p>{{ record.currency_exchange_id }}</p>

                                <!-- Status -->
                                <p>{{ record.currency_name }}</p>

                                <!-- Email -->
                                <p>{{ record.currency_rate }}</p>

                                <!-- Actions -->
                                <div class="flex justify-end">
                                    <template v-if="$can('settings.exchange_rates.edit')">
    <a @click="selectedExchangeRates=1; editModal(record.actions.find(action => action.index === 'edit')?.url)">
                                            <span
                                                :class="record.actions.find(action => action.index === 'edit')?.icon"
                                                class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                            >
                                            </span>
                                        </a>
                                    </template>
                                    <template v-if="$can('settings.exchange_rates.delete')">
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
                <!-- Exchange Rate Create Form -->
                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div" ref="modalForm">
                    <form
                        @submit="handleSubmit($event, updateOrCreate)"
                        ref="exchangeRateCreateForm"
                    >
                        <!-- Modal -->
                        <Dialog ref="exchangeRateUpdateOrCreateModal"><template #header>
                                <p class="text-lg font-bold text-gray-800 dark:text-white">
                                    <span v-if="selectedExchangeRates">
                                        {{ $t('admin::app.settings.exchange-rates.index.edit.title') }}
    </span>

                                    <span v-else>
                                        {{ $t('admin::app.settings.exchange-rates.index.create.title') }}
    </span>
                                </p>
                            </template><template #content>

                                <FormControl type="hidden" name="id" v-model="selectedExchangeRate.id" />
                                <!-- Currency Code -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.settings.exchange-rates.index.create.source-currency') }}
    </FormLabel>
                                    <FormControl type="text" name="base_currency" :disabled="true" :value="$core.getBaseCurrencyCode()" />
    </FormField>
                                <!-- Target Currency -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.settings.exchange-rates.index.create.target-currency') }}
    </FormLabel>
                                    <FormControl type="select" name="target_currency" rules="required" v-model="selectedExchangeRate.target_currency" :label="$t('admin::app.settings.exchange-rates.index.create.target-currency')">
                                        <!-- Default Option -->
                                        <option value="">
                                            {{ $t('admin::app.settings.exchange-rates.index.create.select-target-currency') }}
    </option>

                                        <option
                                            v-for="currency in currencies"
                                            :value="currency.id"
                                            :selected="currency.id == selectedExchangeRate.target_currency"
                                            v-show="currency.code !== `${$core.getBaseCurrencyCode()}`"
                                        >
                                            {{ currency.name }}
                                        </option>
                                    </FormControl>
                                    <FormError control-name="target_currency" />
    </FormField>
                                <!-- Rate -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.settings.exchange-rates.index.create.rate') }}
    </FormLabel>
                                    <FormControl type="text" name="rate" rules="required" :value="$old('rate')" v-model="selectedExchangeRate.rate" :label="$t('admin::app.settings.exchange-rates.index.create.rate')" :placeholder="$t('admin::app.settings.exchange-rates.index.create.rate')" />
                                    <FormError control-name="rate" />
    </FormField>
    </template><template #footer>
                                <!-- Save Button -->
                                <Button button-type="button" class="primary-button" :title="$t('admin::app.settings.exchange-rates.index.create.save-btn')" :loading="isLoading" :disabled="isLoading" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>
    </form>
                </AdminForm>        
</template>
