<!-- `v-create-customer-form`, ported from resources/views/admin/customers/customers/index/create.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCreateCustomerForm',
    data() {
        return {
            groups: ($props().groups),

            channels: ($props().channels),

            isLoading: false,
        };
    },

    methods: {
        openModal() {
            this.$refs.customerCreateModal.open();
        },

        create(params, { resetForm, setErrors }) {
            this.isLoading = true;

            this.$axios.post(`${$route('admin.customers.customers.store')}`, params)
                .then((response) => {
                    this.$refs.customerCreateModal.close();

                    this.$emit('customer-created', response.data.data);

                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    resetForm();

                    this.isLoading = false;
                })
                .catch(error => {                            
                    this.isLoading = false;

                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });
        }
    }
})
</script>

<template>
            <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                <form @submit="handleSubmit($event, create)">
                    <!-- Customer Create Modal -->
                    <Dialog ref="customerCreateModal"><template #header>
                            <p class="text-lg font-bold text-gray-800 dark:text-white">
                                {{ $t('admin::app.customers.customers.index.create.title') }}
    </p>
                        </template><template #content>

                            <div class="flex gap-4 max-sm:flex-wrap">
                                <!-- First Name -->
                                <FormField class="mb-2.5 w-full">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.customers.customers.index.create.first-name') }}
    </FormLabel>
                                    <FormControl type="text" id="first_name" name="first_name" rules="required" :label="$t('admin::app.customers.customers.index.create.first-name')" :placeholder="$t('admin::app.customers.customers.index.create.first-name')" />
                                    <FormError control-name="first_name" />
    </FormField>
                                <!-- Last Name -->
                                <FormField class="mb-2.5 w-full">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.customers.customers.index.create.last-name') }}
    </FormLabel>
                                    <FormControl type="text" id="last_name" name="last_name" rules="required" :label="$t('admin::app.customers.customers.index.create.last-name')" :placeholder="$t('admin::app.customers.customers.index.create.last-name')" />
                                    <FormError control-name="last_name" />
    </FormField>
    </div>

                            <!-- Email -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.customers.customers.index.create.email') }}
    </FormLabel>
                                <FormControl type="email" id="email" name="email" rules="required|email" :label="$t('admin::app.customers.customers.index.create.email')" placeholder="email@example.com" />
                                <FormError control-name="email" />
    </FormField>
                            <!-- Contact Number -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.customers.customers.index.create.phone') }}
    </FormLabel>
                                <FormControl type="text" id="phone" name="phone" rules="phone" :label="$t('admin::app.customers.customers.index.create.phone')" :placeholder="$t('admin::app.customers.customers.index.create.phone')" />
                                <FormError control-name="phone" />
    </FormField>
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.customers.customers.index.create.date-of-birth') }}
    </FormLabel>
                                <FormControl type="date" id="dob" name="date_of_birth" :label="$t('admin::app.customers.customers.index.create.date-of-birth')" :placeholder="$t('admin::app.customers.customers.index.create.date-of-birth')" />
                                <FormError control-name="date_of_birth" />
    </FormField>
                            <!-- Gender -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.customers.customers.index.create.gender') }}
    </FormLabel>
                                <FormControl type="select" id="gender" name="gender" rules="required" :label="$t('admin::app.customers.customers.index.create.gender')">
                                    <option value="">
                                        {{ $t('admin::app.customers.customers.index.create.select-gender') }}
    </option>

                                    <option value="Male">
                                        {{ $t('admin::app.customers.customers.index.create.male') }}
    </option>

                                    <option value="Female">
                                        {{ $t('admin::app.customers.customers.index.create.female') }}
    </option>

                                    <option value="Other">
                                        {{ $t('admin::app.customers.customers.index.create.other') }}
    </option>
                                </FormControl>
                                <FormError control-name="gender" />
    </FormField>
                            <div class="flex gap-4 max-sm:flex-wrap">
                                <!-- Channel -->
                                <FormField class="w-full">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.customers.customers.index.create.channel') }}
    </FormLabel>
                                    <FormControl type="select" id="channel" name="channel_id" rules="required" :label="$t('admin::app.customers.customers.index.create.channel')" :value="channels[0]?.id">
                                        <option
                                            v-for="channel in channels"
                                            :value="channel.id"
                                            selected
                                        >
                                            {{ channel.name }} ({{ channel.code }})
                                        </option>
                                    </FormControl>
                                    <FormError control-name="channel_id" />
    </FormField>
                                <!-- Customer Group -->
                                <FormField class="w-full">
                                    <FormLabel>
                                        {{ $t('admin::app.customers.customers.index.create.customer-group') }}
    </FormLabel>
                                    <FormControl type="select" id="customerGroup" name="customer_group_id" :label="$t('admin::app.customers.customers.index.create.customer-group')" :value="groups[0]?.id">
                                        <option
                                            v-for="group in groups"
                                            :value="group.id"
                                            selected
                                        >
                                            {{ group.name }}
                                        </option>
                                    </FormControl>
                                    <FormError control-name="customer_group_id" />
    </FormField>
    </div>

                        </template><template #footer>
                            <!-- Save Button -->
                            <Button button-type="submit" class="primary-button justify-center" :title="$t('admin::app.customers.customers.index.create.save-btn')" :loading="isLoading" :disabled="isLoading" />
    </template>
                        <!-- Modal Header -->

                        <!-- Modal Content -->

                        <!-- Modal Footer -->

                    </Dialog>
    </form>
            </AdminForm>    
</template>
