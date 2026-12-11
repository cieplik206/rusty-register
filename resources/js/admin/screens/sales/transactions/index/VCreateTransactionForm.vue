<!-- `v-create-transaction-form`, ported from resources/views/admin/sales/transactions/index.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCreateTransactionForm',
    data() {
        return {
            paymentMethods: ($props().paymentMethods),

            isLoading: false,
        };
    },

    methods: {
        store(params, { setErrors, resetForm }) {
            this.isLoading = true;

            this.$axios.post(`${$route('admin.sales.transactions.store')}`, params)
                .then((response) => {
                    this.isLoading = false;

                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    this.$refs.transactionModel.toggle();

                    this.$parent.$refs.transactionDrawer.$refs.datagrid.get()

                    resetForm();
                })
                .catch((error) => {
                    this.isLoading = false;

                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    } else {
                        this.$emitter.emit('add-flash', { type: 'error', message: error.response.data.message });
                    }
                });
        },
    },
})
</script>

<template>
                <div>
                    <button
                        type="button"
                        class="primary-button"
                        @click="$refs.transactionModel.toggle()"
                    >
                        {{ $t('admin::app.sales.transactions.index.create.create-transaction') }}
    </button>

                    <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                        <form @submit="handleSubmit($event, store)">
                            <!-- Customer Create Modal -->
                            <Dialog ref="transactionModel"><template #header>
                                    <p class="text-lg font-bold text-gray-800 dark:text-white">
                                        {{ $t('admin::app.sales.transactions.index.create.create-transaction') }}
    </p>
                                </template><template #content>
                                    <!-- Invoice Id -->
                                    <FormField class="mb-2.5 w-full">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.sales.transactions.index.create.invoice-id') }}
    </FormLabel>
                                        <FormControl type="text" id="invoice_id" name="invoice_id" rules="required" :label="$t('admin::app.sales.transactions.index.create.invoice-id')" :placeholder="$t('admin::app.sales.transactions.index.create.invoice-id')" />
                                        <FormError control-name="invoice_id" />
    </FormField>
                                    <!-- Payment Method -->
                                    <FormField class="mb-2.5 w-full">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.sales.transactions.index.create.payment-method') }}
    </FormLabel>
                                        <FormControl type="select" id="payment_method" name="payment_method" rules="required" :label="$t('admin::app.sales.transactions.index.create.payment-method')" :placeholder="$t('admin::app.sales.transactions.index.create.payment-method')">
                                            <option
                                                v-for="paymentMethod in paymentMethods"
                                                :value="paymentMethod.method"
                                                v-text="paymentMethod.method_title"
                                            >
                                            </option>
                                        </FormControl>
                                        <FormError control-name="payment_method" />
    </FormField>
                                    <!-- Amount -->
                                    <FormField class="mb-2.5 w-full">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.sales.transactions.index.create.amount') }}
    </FormLabel>
                                        <FormControl type="text" id="amount" name="amount" rules="required" :label="$t('admin::app.sales.transactions.index.create.amount')" :placeholder="$t('admin::app.sales.transactions.index.create.amount')" />
                                        <FormError control-name="amount" />
    </FormField>
    </template><template #footer>
                                    <!-- Save Button -->
                                    <Button button-type="submit" class="primary-button" :title="$t('admin::app.sales.transactions.index.create.save-transaction')" :loading="isLoading" :disabled="isLoading" />
    </template>
                                <!-- Modal Header -->

                                <!-- Modal Content -->

                                <!-- Modal Footer -->

                            </Dialog>
    </form>
                    </AdminForm>
    </div>
</template>
