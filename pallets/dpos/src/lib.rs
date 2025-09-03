#![cfg_attr(not(feature = "std"), no_std)]

pub use pallet::*;

#[cfg(test)]
mod mock;

#[cfg(test)]
mod tests;

#[cfg(feature = "runtime-benchmarks")]
mod benchmarking;

// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/polkadot_sdk/frame_runtime/index.html
// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/guides/your_first_pallet/index.html
// https://paritytech.github.io/polkadot-sdk/master/frame_support/attr.pallet.html#dev-mode-palletdev_mode
#[frame_support::pallet(dev_mode)]
pub mod pallet {
	use sp_std::collections::btree_map::BTreeMap;
	use frame_support::{
		pallet_prelude::*,
		traits::{
			fungible::{self, hold::Mutate, Mutate as FungibleMutate},
			tokens::Precision,
			FindAuthor,
		},
	};
	use frame_system::pallet_prelude::*;
	use sp_runtime::traits::{Zero, Saturating};
	use sp_std::prelude::*;

	pub trait ReportNewValidatorSet<AccountId> {
		fn report_new_validator_set(_new_set: Vec<AccountId>);
	}

	pub type BalanceOf<T> = <<T as Config>::NativeBalance as fungible::Inspect<
		<T as frame_system::Config>::AccountId,
	>>::Balance;

	#[pallet::pallet]
	pub struct Pallet<T>(_);

	/// Configure the pallet by specifying the parameters and types on which it depends.
	#[pallet::config]
	pub trait Config: frame_system::Config {
		/// Because this pallet emits events, it depends on the runtime's definition of an event.
		/// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/reference_docs/frame_runtime_types/index.html
		type RuntimeEvent: From<Event<Self>> + IsType<<Self as frame_system::Config>::RuntimeEvent>;

		/// Type to access the Balances Pallet.
		type NativeBalance: fungible::Inspect<Self::AccountId>
			+ fungible::Mutate<Self::AccountId>
			+ fungible::hold::Inspect<Self::AccountId>
			+ fungible::hold::Mutate<Self::AccountId, Reason = Self::RuntimeHoldReason>
			+ fungible::freeze::Inspect<Self::AccountId>
			+ fungible::freeze::Mutate<Self::AccountId>;

		/// The maximum number of authorities that the pallet can hold.
		type MaxValidators: Get<u32>;

		type MaxDelegatorsPerValidator: Get<u32>;

		/// The number of blocks to get new validators in.
		type ValidatorEra: Get<u8>;

		/// Find the author of a block. A fake provide for this type is provided in the runtime. You
		/// can use a similar mechanism in your tests.
		type FindAuthor: FindAuthor<Self::AccountId>;

		/// Report the new validators to the runtime. This is done through a custom trait defined in
		/// this pallet.
		type ReportNewValidatorSet: ReportNewValidatorSet<Self::AccountId>;

		/// Overarching hold reason.
		type RuntimeHoldReason: From<HoldReason>;

		/// The reward a validator gets for each block.
		type BlockValidatorReward: Get<BalanceOf<Self>>;

		/// The reward all delegators share (rewarded proportional to their stake) fpr eacj block.
		type BlockDelegatorsReward: Get<BalanceOf<Self>>;

		/// The minimum a delegator needs to stake in order to join.
		type MinStakePerDelegator: Get<BalanceOf<Self>>;
	}

	/// A reason for the pallet placing a hold on funds.
	#[pallet::composite_enum]
	pub enum HoldReason {
		/// Funds are held in the pallet.
		#[codec(index = 0)]
		DposHold,
	}

	/// The pallet's storage items.
	/// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/guides/your_first_pallet/index.html#storage
	/// https://paritytech.github.io/polkadot-sdk/master/frame_support/pallet_macros/attr.storage.html

	/// The amount of stake/votes each validator holds towards them.
	#[pallet::storage]
	pub type ValidatorsToStake<T: Config> =
		StorageMap<Key = T::AccountId, Value = BalanceOf<T>, QueryKind = ValueQuery>;

	/// A map of the validator to the individual delegators who voted towards them and with what
	/// stake.
	#[pallet::storage]
	pub type ValidatorDelegators<T: Config> = StorageMap<
		Key = T::AccountId, // validator
		Value = BoundedVec<(T::AccountId, BalanceOf<T>), T::MaxDelegatorsPerValidator>, /* Vec<Delegator, AmountStaked> */
	>;

	/// A map of delegators to their stakes.
	#[pallet::storage]
	pub type DelegatorsToStake<T: Config> = StorageMap<Key = T::AccountId, Value = BalanceOf<T>>;

	/// A map of delegators to the validator they have staked towards.
	#[pallet::storage]
	pub type DelegatorsToValidator<T: Config> =
		StorageMap<Key = T::AccountId, Value = T::AccountId>; // <Delegator, Validator>

	/// Value of the maximum delegators each validator can have.
	#[pallet::storage]
	pub type MaxDelegatorsPerValidator<T: Config> = StorageValue<Value = u32>;

	/// A map of the accounts to the rewards they have collected over an era (so the rewards can be
	/// batched).
	#[pallet::storage]
	pub type RewardsPerEra<T: Config> =
		StorageMap<Key = T::AccountId, Value = BalanceOf<T>, QueryKind = ValueQuery>;


	#[derive(Encode, Decode, TypeInfo, Clone, PartialEq, Eq, Debug)]
	pub enum DelegationNodeType {
		Validator,
		Delegator
	}
	#[derive(Encode, Decode, TypeInfo, Clone, PartialEq, Eq, Debug)]
	pub struct DelegationNode<AccountId, Balance> {
		pub delegator: AccountId,
		pub delegated_to: Option<AccountId>, // Who this delegator delegates to
		pub stake: Balance,
		pub node_type: DelegationNodeType,
	}

	#[pallet::storage]
	pub type DelegationChain<T: Config> = StorageMap<
		Key = T::AccountId,
		Value = DelegationNode<T::AccountId, BalanceOf<T>>
	>;

	/// Pallets use events to inform users when important changes are made.
	/// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/guides/your_first_pallet/index.html#event-and-error
	#[pallet::event]
	#[pallet::generate_deposit(pub(super) fn deposit_event)]
	pub enum Event<T: Config> {
		/// We usually use passive tense for events.
		ValidatorStored {
			who: T::AccountId,
		},
		Vote {
			validator: T::AccountId,
			delegator: T::AccountId,
			stake: BalanceOf<T>,
		},
		StakeUpdated {
			who: T::AccountId,
			new_stake: BalanceOf<T>,
		},
	}

	/// Errors inform users that something went wrong.
	/// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/guides/your_first_pallet/index.html#event-and-error
	#[pallet::error]
	pub enum Error<T> {
		ValidatorNotRegistered,
		DelegatorNotRegistered,
		ValidatorAlreadyRegistered,
		DelegatorAlreadyRegistered,
		AlreadyVoted,
		DidNotVote,
		TooManyValidators,
		TooManyDelegators,
		NoStakeSpecified,
		StakeTooLow,
	}

	/// Dispatchable functions allows users to interact with the pallet and invoke state changes.
	/// These functions materialize as "extrinsics", which are often compared to transactions.
	/// Dispatchable functions must be annotated with a weight and must return a DispatchResult.
	/// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/guides/your_first_pallet/index.html#dispatchables
	#[pallet::call]
	impl<T: Config> Pallet<T> {
		/// Force update the validator set (root only).
		pub fn force_report_new_validators(
			origin: OriginFor<T>,
			new_set: Vec<T::AccountId>,
		) -> DispatchResult {
			ensure_root(origin)?;
			ensure!(
				(new_set.len() as u32) < T::MaxValidators::get(),
				Error::<T>::TooManyValidators
			);
			T::ReportNewValidatorSet::report_new_validator_set(new_set);
			Ok(())
		}

		/// Register as a validator candidate.
		pub fn register_validator(origin: OriginFor<T>) -> DispatchResult {
			let account = ensure_signed(origin)?;

			if <ValidatorsToStake<T>>::contains_key(account.clone()) {
				return Err(Error::<T>::ValidatorAlreadyRegistered.into());
			}

			// <ValidatorsToStake<T>>::insert(account.clone(), BalanceOf::<T>::zero());
			<DelegationChain<T>>::insert(account.clone(), DelegationNode {
				delegator: account.clone(),
				delegated_to: None,
				stake: BalanceOf::<T>::zero(),
				node_type: DelegationNodeType::Validator,
			});
			Self::deposit_event(Event::ValidatorStored { who: account });

			Ok(())
		}

		/// Stake tokens to become a delegator.
		pub fn stake(origin: OriginFor<T>, stake: BalanceOf<T>) -> DispatchResult {
			// 1. verify origin as signed
			if stake.is_zero() {
				return Err(Error::<T>::NoStakeSpecified.into())
			}
			let min_stake = T::MinStakePerDelegator::get();
			if stake < min_stake {
				return Err(Error::<T>::StakeTooLow.into())
			}

			let account = ensure_signed(origin)?;
			T::NativeBalance::hold(
				&HoldReason::DposHold.into(),
				&account,
				stake.clone().into(),
			)?;
			if let Some(node) = <DelegationChain<T>>::get(account.clone()) {
				Self::update_node_stake(node.delegator, stake, true);
			} else {
				Self::add_to_chain(DelegationNode{
					delegator: account.clone(),
					delegated_to: None,
					stake,
					node_type: DelegationNodeType::Delegator
				});
			}

			Ok(())
		}

		/// Unstake tokens and release them from hold.
		pub fn unstake(origin: OriginFor<T>, value: BalanceOf<T>) -> DispatchResult {
			let account = ensure_signed(origin)?;
			if <DelegatorsToStake<T>>::get(&account).is_some() {
				let amount_released = T::NativeBalance::release(
					&HoldReason::DposHold.into(),
					&account,
					value,
					Precision::Exact,
				)?;
				Self::update_node_stake(account.clone(), amount_released, false);

				if let Some(updated_node) = <DelegationChain<T>>::get(&account) {
					Self::deposit_event(Event::StakeUpdated { who: account, new_stake: updated_node.stake.clone() });
				}
			} else {
				return Err(Error::<T>::DelegatorNotRegistered.into());
			}

			Ok(())
		}

		/// Vote for a validator with your staked tokens.
		pub fn vote(origin: OriginFor<T>, validator: T::AccountId) -> DispatchResult {
			let account = ensure_signed(origin)?;

			// make sure that delegator exist & make sure that validator exists
			if let Some(_node) = <DelegationChain<T>>::get(&account) {
				Self::set_vote(account, validator)?;
			} else {
				return Err(Error::<T>::DelegatorNotRegistered.into())
			}

			Ok(())
		}

		/// Remove your vote from the current validator.
		pub fn unvote(origin: OriginFor<T>) -> DispatchResult {
			let account = ensure_signed(origin)?;

			if let Some(_validator) = <DelegationChain<T>>::get(&account) {
				// make sure that delegator exist & make sure that validator exists
				Self::remove_vote(account)?;
				Ok(())
			} else {
				return Err(Error::<T>::DelegatorNotRegistered.into())
			}
		}
	}

	impl<T: Config> Pallet<T> {
		/// Find the account ID of the current block author.
		pub fn find_author() -> Option<T::AccountId> {
			// If you want to see a realistic example of the `FindAuthor` interface, see
			// `pallet-authorship`.
			T::FindAuthor::find_author::<'_, Vec<_>>(Default::default())
		}
	}

	#[pallet::hooks]
	impl<T: Config> Hooks<BlockNumberFor<T>> for Pallet<T> {
		fn on_initialize(bn: BlockNumberFor<T>) -> Weight {
			if let Some(author) = Self::find_author() {
				if let Err(e) = Self::store_rewards(author) {
					log::error!(target: "dpos", "error storing rewards: {:?}", e);
				}
			}

			if bn % T::ValidatorEra::get().into() == BlockNumberFor::<T>::zero() {
				// give rewards
				if let Err(e) = Self::send_and_flush_rewards() {
					log::error!(target: "dpos", "error sending rewards: {:?}", e);
				}

				// update validator set
				let max_active_validators = T::MaxValidators::get();
				let top_n_validators = Self::get_top_n_validators(max_active_validators as i32);
				T::ReportNewValidatorSet::report_new_validator_set(top_n_validators); // dispatch?
			}

			Weight::zero() // TODO what do we do here?
		}
	}

	#[pallet::genesis_config]
	#[derive(frame_support::DefaultNoBound)]
	pub struct GenesisConfig<T: Config> {
		pub initial_validators: Vec<T::AccountId>,
	}

	#[pallet::genesis_build]
	impl<T: Config> BuildGenesisConfig for GenesisConfig<T> {
		fn build(&self) {
			let bounded_validators: BoundedVec<_, T::MaxValidators> =
				BoundedVec::truncate_from(self.initial_validators.clone());
			if bounded_validators.len() < self.initial_validators.len() {
				log::warn!(target: "dpos", "more validators configured than expected");
			}

			for v in &bounded_validators {
				<ValidatorsToStake<T>>::insert(v, BalanceOf::<T>::zero());
			}
		}
	}

	impl<T: Config> Pallet<T> {
		/// Add a new node to the delegation chain
		pub fn add_to_chain(new_node: DelegationNode<T::AccountId, BalanceOf<T>>) {
			// Insert the new node
			<DelegationChain<T>>::insert(new_node.delegator.clone(), new_node.clone());
			
			// Propagate stake changes downstream if this node delegates to someone
			if let Some(_) = new_node.delegated_to {
				Self::propagate_stake_change(new_node.delegator.clone(), new_node.stake, true);
			}
		}

		pub fn set_vote(delegator: T::AccountId, validator: T::AccountId) -> DispatchResult { // TODO have a validator flag?
			if let Some(mut n) = <DelegationChain<T>>::get(delegator.clone()) {
				if !<DelegationChain<T>>::contains_key(validator.clone()) {
					return Err(Error::<T>::ValidatorNotRegistered.into());
				}
				n.delegated_to = Some(validator.clone());
				<DelegationChain<T>>::insert(delegator.clone(), n.clone());
				Self::propagate_stake_change(delegator.clone(), n.stake, true);
				Self::deposit_event(Event::Vote {
					validator,
					delegator,
					stake: n.stake,
				});
				Ok(())
			} else {
				Err(Error::<T>::DelegatorNotRegistered.into())
			}
		}

		pub fn remove_vote(delegator: T::AccountId) -> DispatchResult {
			if let Some(mut n) = <DelegationChain<T>>::get(delegator.clone()) {
				if n.delegated_to == None {
					return Err(Error::<T>::DidNotVote.into());
				}
				Self::propagate_stake_change(delegator.clone(), n.stake, false);
				n.delegated_to = None;
				<DelegationChain<T>>::insert(delegator, n);
				Ok(())
			} else {
				Err(Error::<T>::DelegatorNotRegistered.into())
			}
		}

		pub fn remove_from_chain(new_node: DelegationNode<T::AccountId, BalanceOf<T>>) {
			// Insert the new node
			let _stake = new_node.stake;
			<DelegationChain<T>>::remove(new_node.delegator.clone());

			// Propagate stake changes downstream if this node delegates to someone
			if let Some(_) = new_node.delegated_to {
				Self::propagate_stake_change(new_node.delegator.clone(), new_node.stake, false);
			}
		}

		/// Update stake for existing node (+ or - amount)
		pub fn update_node_stake(delegator: T::AccountId, stake_change: BalanceOf<T>, is_addition: bool) {
			if let Some(mut node) = <DelegationChain<T>>::get(&delegator) {
				// Update the node's stake
				if is_addition {
					node.stake = node.stake.saturating_add(stake_change);
				} else {
					node.stake = node.stake.saturating_sub(stake_change);
				}
				
				// Store updated node
				<DelegationChain<T>>::insert(delegator.clone(), node.clone());
				
				// Propagate changes downstream
				Self::propagate_stake_change(delegator, stake_change, is_addition);
			}
		}

		/// Propagate stake changes through the delegation chain
		fn propagate_stake_change(start_delegator: T::AccountId, amount: BalanceOf<T>, is_addition: bool) {
			let mut visited = BTreeMap::new();
			let mut current_delegator = start_delegator;

			for _ in 0..3 { // TODO configure this as the max hops
				// Check for cycles
				if visited.insert(current_delegator.clone(), ()).is_some() {
					break;
				}

				if let Some(node) = <DelegationChain<T>>::get(&current_delegator) {
					// If this node delegates to someone, update their stake
					if let Some(delegated_to) = node.delegated_to.clone() {
						<DelegationChain<T>>::mutate(&delegated_to, |target_node| {
							if let Some(target) = target_node {
								if is_addition {
									target.stake = target.stake.saturating_add(amount);
								} else {
									target.stake = target.stake.saturating_sub(amount);
								}
							}
						});
						current_delegator = delegated_to;
					} else {
						break;
					}
				} else {
					break;
				}
			}
		}

		/// Get the top N validators by stake amount.
		pub fn get_top_n_validators(n: i32) -> Vec<T::AccountId> {
			let mut validators: Vec<(T::AccountId, BalanceOf<T>)> =
				ValidatorsToStake::<T>::iter().collect();
			validators.sort_by(|a, b| b.1.cmp(&a.1)); // Sort by stake descending
			validators.into_iter().take(n as usize).map(|(a, _b)| a).collect()
		}

		/// Distribute accumulated rewards and clear the rewards storage.
		pub fn send_and_flush_rewards() -> DispatchResult {
			let mut count = 0;
			for (acc, balance) in RewardsPerEra::<T>::iter() {
				T::NativeBalance::mint_into(&acc, balance)?;
				count += 1;
			}
			let _ = RewardsPerEra::<T>::clear(count, None);

			Ok(())
		}

		/// Store rewards for a validator and their delegators for the current block.
		pub fn store_rewards(validator: T::AccountId) -> DispatchResult {
			RewardsPerEra::<T>::mutate(&validator, |v| {
				*v = v.checked_add(&T::BlockValidatorReward::get()).unwrap_or(*v);
			});

			if let Some(delegators) = ValidatorDelegators::<T>::get(validator) {
				let mut total_balance: BalanceOf<T> = BalanceOf::<T>::zero();
				for (_, balance) in &delegators {
					total_balance = total_balance.checked_add(balance).unwrap_or(total_balance);
				}
				if total_balance == BalanceOf::<T>::zero() {
					return Ok(());
				}

				let total_reward = T::BlockDelegatorsReward::get();
				for (account_id, balance) in &delegators {
					// Convert to u128 for calculations
					let balance_u128: u128 = (*balance).try_into().unwrap_or(0u128);
					let total_balance_u128: u128 = total_balance.try_into().unwrap_or(0u128);
					let total_reward_u128: u128 = total_reward.try_into().unwrap_or(0u128);

					if total_balance_u128 == 0 {
						continue; // Skip to avoid division by zero
					}

					// Simple integer math: (balance * total_reward) / total_balance
					let reward_u128 = (balance_u128 * total_reward_u128) / total_balance_u128;
					let reward: BalanceOf<T> =
						reward_u128.try_into().unwrap_or_else(|_| BalanceOf::<T>::zero());

					RewardsPerEra::<T>::mutate(&account_id, |v| {
						*v = v.checked_add(&reward).unwrap_or(*v);
					});
				}
				Ok(())
			} else {
				Err(Error::<T>::ValidatorNotRegistered.into())
			}
		}
	}
}
