<!-- `v-customer-edit`, ported from resources/views/admin/customers/customers/view.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCustomerEdit',
    props: ['customer'],

    emits: ['update-customer'],

    data() {
        return {
            groups: ($props().groups),

            isLoading: false,
        };
    },

    methods: {
        edit(params, {resetForm, setErrors}) {
            this.isLoading = true;

            let formData = new FormData(this.$refs.customerEditForm);

            formData.append('_method', 'put');

            this.$axios.post(`${$route('admin.customers.customers.update', $props().customer?.id)}`, formData)
                .then((response) => {
                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    this.$emit('update-customer', response.data.data);

                    resetForm();

                    this.isLoading = false;

                    this.$refs.customerEditModal.close();
                })
                .catch(error => {
                    this.isLoading = false;

                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });
        },
    }
})
</script>

<template>
            <!-- Customer Edit Button -->
            <template v-if="$can('customers.customers.edit')">
    <div
                    class="flex cursor-pointer items-center justify-between gap-1.5 px-2.5 text-blue-600 transition-all hover:underline"
                    @click="$refs.customerEditModal.toggle()"
                >
                    {{ $t('admin::app.customers.customers.view.edit.edit-btn') }}
    </div>
            </template>

            <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                <form
                    @submit="handleSubmit($event, edit)"
                    ref="customerEditForm"
                >
                    <!-- Customer Edit Modal -->
                    <Dialog ref="customerEditModal"><template #header>
                            <p class="text-lg font-bold text-gray-800 dark:text-white">
                                {{ $t('admin::app.customers.customers.view.edit.title') }}
    </p>
                        </template><template #content>

                            <div class="flex gap-4 max-sm:flex-wrap">
                                <!--First Name -->
                                <FormField class="mb-2.5 w-full">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.customers.customers.view.edit.first-name') }}
    </FormLabel>
                                    <FormControl type="text" name="first_name" id="first_name" :value="customer.first_name" rules="required" :label="$t('admin::app.customers.customers.view.edit.first-name')" :placeholder="$t('admin::app.customers.customers.view.edit.first-name')" />
                                    <FormError control-name="first_name" />
    </FormField>
                                <!--Last Name -->
                                <FormField class="mb-2.5 w-full">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.customers.customers.view.edit.last-name') }}
    </FormLabel>
                                    <FormControl type="text" name="last_name" :value="customer.last_name" id="last_name" rules="required" :label="$t('admin::app.customers.customers.view.edit.last-name')" :placeholder="$t('admin::app.customers.customers.view.edit.last-name')" />
                                    <FormError control-name="last_name" />
    </FormField>
    </div>

                            <!-- Email -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.customers.customers.view.edit.email') }}
    </FormLabel>
                                <FormControl type="email" name="email" :value="customer.email" id="email" rules="required|email" :label="$t('admin::app.customers.customers.view.edit.email')" placeholder="email@example.com" />
                                <FormError control-name="email" />
    </FormField>
                            <div class="flex gap-4 max-sm:flex-wrap">
                                <!-- Phone -->
                                <FormField class="mb-2.5 w-full">
                                    <FormLabel>
                                        {{ $t('admin::app.customers.customers.view.edit.phone') }}
    </FormLabel>
                                    <FormControl type="text" name="phone" :value="customer.phone" id="phone" rules="phone" :label="$t('admin::app.customers.customers.view.edit.phone')" :placeholder="$t('admin::app.customers.customers.view.edit.phone')" />
                                    <FormError control-name="phone" />
    </FormField>
                                <!-- Date -->
                                <FormField class="mb-2.5 w-full">
                                    <FormLabel>
                                        {{ $t('admin::app.customers.customers.view.edit.date-of-birth') }}
    </FormLabel>
                                    <FormControl type="date" name="date_of_birth" id="dob" :value="customer.date_of_birth" :label="$t('admin::app.customers.customers.view.edit.date-of-birth')" :placeholder="$t('admin::app.customers.customers.view.edit.date-of-birth')" />
                                    <FormError control-name="date_of_birth" />
    </FormField>
    </div>

                            <div class="flex gap-4 max-sm:flex-wrap">
                                <!-- Gender -->
                                <FormField class="w-full">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.customers.customers.view.edit.gender') }}
    </FormLabel>
                                    <FormControl type="select" name="gender" :value="customer.gender" id="gender" rules="required" :label="$t('admin::app.customers.customers.view.edit.gender')">
                                        <option value="Male">
                                            {{ $t('admin::app.customers.customers.view.edit.male') }}
    </option>

                                        <option value="Female">
                                            {{ $t('admin::app.customers.customers.view.edit.female') }}
    </option>

                                        <option value="Other">
                                            {{ $t('admin::app.customers.customers.view.edit.other') }}
    </option>
                                    </FormControl>
                                    <FormError control-name="gender" />
    </FormField>
                                <!-- Customer Group -->
                                <FormField class="w-full">
                                    <FormLabel>
                                        {{ $t('admin::app.customers.customers.view.edit.customer-group') }}
    </FormLabel>
                                    <FormControl type="select" name="customer_group_id" :value="customer.customer_group_id" id="customerGroup" :label="$t('admin::app.customers.customers.view.edit.customer-group')">
                                        <option
                                            v-for="group in groups"
                                            :value="group.id"
                                        >
                                            {{ group.name }}
                                        </option>
                                    </FormControl>
    </FormField>
    </div>

                            <div class="flex gap-60 max-sm:flex-wrap">
                                <!-- Customer Status -->
                                <FormField class="mb-0!">
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.status') }}
    </FormLabel>
                                    <FormControl type="hidden" name="status" value="0" />
                                    <FormControl type="switch" name="status" :value="1" :label="$t('admin::app.marketing.promotions.cart-rules.edit.status')" :checked="customer.status" />
    </FormField>
                                <!-- Customer Suspended Status -->
                                <FormField class="mb-0!">
                                    <FormLabel>
                                        {{ $t('admin::app.customers.customers.view.edit.suspended') }}
    </FormLabel>
                                    <FormControl type="hidden" name="is_suspended" value="0" />
                                    <FormControl type="switch" name="is_suspended" :value="1" :label="$t('admin::app.customers.customers.view.edit.suspended')" :checked="customer.is_suspended" />
    </FormField>
    </div>

                        </template><template #footer>
                            <!-- Save Button -->
                            <Button button-type="submit" class="primary-button justify-center" :title="$t('admin::app.customers.customers.view.edit.save-btn')" :loading="isLoading" :disabled="isLoading" />
    </template>
                        <!-- Modal Header -->

                        <!-- Modal Content -->

                        <!-- Modal Footer -->

                    </Dialog>
    </form>
            </AdminForm>
</template>
